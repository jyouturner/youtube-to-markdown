//! What the app knows and does. Every fact about digests, jobs and costs comes from the
//! engine; this only holds the last answer and which screen is open.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::{Player, PlayerState};
use rune::{AppHandle, Image, ImageCache, TextEdit, Tx, Waker};
use rune_json::Value;
use rune_kit::shell::PaneState;

use crate::engine::{Call, Engine};
use crate::model::*;
use crate::os::{COMPUTER, SYSTEM};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Route {
    Library,
    Discover,
    Ideas,
    Ask,
    Reader,
    Jobs,
    Subscriptions,
    Backfill,
    Activity,
    Settings,
    Setup,
}

#[derive(Clone, PartialEq)]
pub enum Filter {
    All,
    Unread,
    Saved,
    Hidden,
    Topic(String),
}

pub enum Link {
    Starting,
    Ready(Engine),
    Down(String),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Good,
    Bad,
}

pub struct Notice {
    pub id: u64,
    pub text: String,
    pub tone: Tone,
    pub open: Option<String>,
}

pub struct Block {
    pub start: f64,
    pub text: String,
}

pub struct Reader {
    pub id: String,
    pub digest: Digest,
    pub tab: Tab,
    pub documents: HashMap<&'static str, String>,
    /// The digest's own folder, which its pictures are named from.
    pub base: PathBuf,
    pub images: HashMap<String, Image>,
    pub media: Option<PathBuf>,
    /// False for a sound-only recording.
    pub has_picture: bool,
    /// The file is one the engine already converted for this player.
    pub converted: bool,
    pub slides: Option<PathBuf>,
    pub audio: Vec<(String, PathBuf)>,
    pub audio_ready: HashMap<String, bool>,
    pub estimates: HashMap<String, f64>,
    pub has_transcript: bool,
    pub transcript: Option<Vec<Block>>,
    pub error: Option<String>,
    pub loading: bool,
    pub player: Option<Player>,
    /// A place to jump to once the transcript or video is ready.
    pub pending_seek: Option<f64>,
    pub tag: TextEdit,
    /// Width and height of each picture, to leave room for it until it's decoded.
    pub picture_sizes: HashMap<String, [f32; 2]>,
    /// Stands in for a picture that isn't decoded yet.
    pub blank: Option<Image>,
    /// How many pictures were decoded when the page was last built.
    pub pictures_ready: usize,
    pub last_time: f64,
    pub last_frame: Option<f64>,
    /// The spoken text being played, and its player.
    pub sound: Option<(Tab, Player)>,
    pub sound_time: f64,
    /// How many words each text has. Only the ones that exist are in it.
    pub words: HashMap<String, u64>,
    /// What to call a file made from this digest.
    pub file_name: String,
    /// The parts ticked in the download window, while it's open.
    pub download: Option<Vec<Tab>>,
}

impl Reader {
    pub fn has(&self, tab: Tab) -> bool {
        match tab {
            Tab::Slides => self.slides.is_some(),
            Tab::Audio => !self.audio.is_empty(),
            Tab::Transcript => self.has_transcript,
            _ => self.documents.contains_key(tab.key()),
        }
    }

    pub fn video(&self) -> Option<&Player> {
        self.player.as_ref()
    }

    pub fn voice(&self) -> Option<&Player> {
        self.sound.as_ref().map(|(_, p)| p)
    }
}

/// Which of the reader's two players a control is for.
pub type Which = fn(&Reader) -> Option<&Player>;

/// One link or file in the Add dialog.
pub struct Pick {
    pub url: String,
    pub path: String,
    /// Its name, if it's known before the engine has looked at it.
    pub title: String,
    pub plan: Option<Result<Value, String>>,
    pub started: Option<Result<String, String>>,
}

#[derive(Default)]
pub struct Add {
    pub open: bool,
    pub link: TextEdit,
    pub slides: bool,
    pub picks: Vec<Pick>,
    pub busy: bool,
    pub run: u64,
}

#[derive(Default)]
pub struct Backfill {
    pub url: String,
    pub plan: Option<Value>,
    pub error: Option<String>,
    pub count: TextEdit,
    pub starting: bool,
}

/// What a note's "Open" button stands for when it opens the Ideas page and not a digest.
/// No video's ID has a colon in it.
pub const OPEN_IDEAS: &str = "page:ideas";

/// The Ideas page: what the engine last said, and what is being typed. Costs, limits and
/// which question comes next are the engine's; this holds none of them.
pub struct Ideas {
    /// `/ideas`, as the engine sent it.
    pub page: Value,
    pub rev: String,
    pub error: Option<String>,
    /// An older idea opened from the list, shown in place of the newest.
    pub shown: Option<Value>,
    /// The question to use next, when it isn't the one that has waited longest.
    pub pick: Option<i64>,
    pub starting: bool,
    /// The question being written: 0 for a new one.
    pub editing: Option<i64>,
    pub question: TextEdit,
    pub why: TextEdit,
    pub note: TextEdit,
    pub reaction: TextEdit,
    pub field: TextEdit,
    /// Choosing an answer again for an idea that has one.
    pub changing: bool,
    /// The folded parts that are open.
    pub open: HashSet<&'static str>,
}

impl Default for Ideas {
    fn default() -> Ideas {
        let blank = || TextEdit::new("");
        Ideas {
            page: Value::Null,
            rev: String::new(),
            error: None,
            shown: None,
            pick: None,
            starting: false,
            editing: None,
            question: blank(),
            why: blank(),
            note: blank(),
            reaction: blank(),
            field: blank(),
            changing: false,
            open: HashSet::new(),
        }
    }
}

impl Ideas {
    /// The idea on the page: one opened from the list, or the newest that has ended.
    pub fn idea(&self) -> Option<&Value> {
        self.shown.as_ref().or_else(|| self.page.get("current").filter(|c| !c.is_null()))
    }

    pub fn active(&self) -> Vec<&Value> {
        list(&self.page, "questions").iter().filter(|q| st(q, "status") == "active").collect()
    }

    /// True when the next run would choose its own question: the engine says it would, and
    /// no question is picked here.
    pub fn chooses(&self) -> bool {
        let picked = self.pick.is_some_and(|id| self.active().iter().any(|q| num(q, "id") as i64 == id));
        self.page.get("choose").and_then(Value::as_bool).unwrap_or(false) && !picked
    }

    /// The question the next run would use, or none when the run chooses it.
    pub fn next_question(&self) -> Option<&Value> {
        if self.chooses() {
            return None;
        }
        let active = self.active();
        let by_id = |id: i64| active.iter().copied().find(|q| num(q, "id") as i64 == id);
        self.pick.and_then(by_id).or_else(|| num_opt(&self.page, "next_question").and_then(|id| by_id(id as i64))).or_else(|| active.first().copied())
    }
}

/// One question to the library and what came back.
#[derive(Default)]
pub struct Ask {
    pub query: TextEdit,
    /// The question on the page; empty before the first one.
    pub asked: String,
    /// `None` while the engine is answering.
    pub answer: Option<Result<Answer, String>>,
}

#[derive(Default)]
pub struct Discover {
    pub query: TextEdit,
    /// The search shown, or empty for the subscriptions' newest videos.
    pub searched: String,
    /// What the search found; `None` while it runs.
    pub results: Option<Result<Vec<Found>, String>>,
    pub feed: Option<Result<Vec<Found>, String>>,
    pub loading: bool,
    /// How many subscriptions there are, and the ones that couldn't be read.
    pub sources: usize,
    pub failed: Vec<String>,
    /// Videos asked for here, with each one's newest job before that: it's starting
    /// until a newer job shows up.
    pub starting: HashMap<String, i64>,
}

impl Discover {
    /// The list on the page, once it's there.
    pub fn shown(&self) -> Option<&Result<Vec<Found>, String>> {
        if self.searched.is_empty() { self.feed.as_ref() } else { self.results.as_ref() }
    }
}

/// How far a found video is from being a digest.
pub enum Stage<'a> {
    New,
    Starting,
    Running(&'a Job),
    Failed(&'a Job),
    Here,
}

#[derive(Default)]
pub struct Edits {
    /// One box per provider, in the order of `settings.api_keys`.
    pub keys: [TextEdit; 3],
    pub voice: TextEdit,
    pub rate: TextEdit,
    pub eleven_voice: TextEdit,
    pub eleven_model: TextEdit,
}

pub struct App {
    pub handle: Option<AppHandle<App>>,
    pub waker: Option<Waker>,
    pub cache: Option<ImageCache>,
    pub link: Link,
    pub sidebar: PaneState,
    pub route: Route,

    pub filter: Filter,
    pub search: TextEdit,
    pub searched: String,
    /// What the box held when it last changed, and when: a search starts once typing pauses.
    typed: (String, Option<Instant>),
    /// The search `hits` answers.
    pub answered: String,
    pub hits: Vec<Hit>,
    pub digests: Vec<Digest>,
    /// Each digest's picture, by digest ID, with the path it was read from.
    pub covers: HashMap<String, (String, Image)>,
    covers_ready: usize,
    pub loaded: bool,
    pub topics: Vec<(String, i64)>,
    pub total: i64,
    pub unread: i64,
    pub library_rev: String,

    pub jobs: Vec<Job>,
    pub jobs_seen: bool,
    pub polling: bool,
    pub job_log: Option<(i64, String)>,
    /// Failed jobs taken off the library page.
    pub put_away: HashSet<i64>,

    pub reader: Option<Reader>,
    pub discover: Discover,
    pub ask: Ask,
    pub ideas: Ideas,
    /// The page the back button in a digest returns to.
    pub reader_from: Route,
    pub add: Add,
    /// What one more video usually costs, and from what price the engine asks.
    pub usual: Value,
    pub deleting: bool,
    pub about: bool,

    pub subs: Value,
    pub channel: TextEdit,
    pub adding_channel: bool,
    pub backfill: Backfill,

    pub activity: Value,
    pub runs_filter: usize,
    pub bar: Option<usize>,
    pub budget: Value,
    pub settings: Value,
    pub setup: Value,
    pub edits: Edits,
    pub saving_key: Option<usize>,
    pub checking_prices: bool,
    model_change: String,
    pub select: Option<&'static str>,
    pub login_item: Option<bool>,

    pub notice: Option<Notice>,
    pub notices: u64,
    pub drop_hover: bool,
    pub tray_key: String,
}

impl App {
    pub fn new() -> App {
        App {
            handle: None,
            waker: None,
            cache: None,
            link: Link::Starting,
            sidebar: PaneState::new(248.0).range(200.0, 360.0),
            route: Route::Library,
            filter: Filter::All,
            search: TextEdit::new(""),
            searched: String::new(),
            typed: (String::new(), None),
            answered: String::new(),
            hits: Vec::new(),
            digests: Vec::new(),
            covers: HashMap::new(),
            covers_ready: 0,
            loaded: false,
            topics: Vec::new(),
            total: 0,
            unread: 0,
            library_rev: String::new(),
            jobs: Vec::new(),
            jobs_seen: false,
            polling: false,
            job_log: None,
            put_away: HashSet::new(),
            reader: None,
            discover: Discover::default(),
            ask: Ask::default(),
            ideas: Ideas::default(),
            reader_from: Route::Library,
            add: Add::default(),
            usual: Value::Null,
            deleting: false,
            about: false,
            subs: Value::Null,
            channel: TextEdit::new(""),
            adding_channel: false,
            backfill: Backfill::default(),
            activity: Value::Null,
            runs_filter: 0,
            bar: None,
            budget: Value::Null,
            settings: Value::Null,
            setup: Value::Null,
            edits: Edits::default(),
            saving_key: None,
            checking_prices: false,
            model_change: String::new(),
            select: None,
            login_item: None,
            notice: None,
            notices: 0,
            drop_hover: false,
            tray_key: String::new(),
        }
    }

    // ---- talking to the engine ----

    /// Sends one request off the main thread and hands the answer to `then` on it. With no
    /// window (snapshots, tests) it runs in place, so a scene is complete when it returns.
    pub fn call(&mut self, call: Call, then: impl FnOnce(&mut App, Result<Value, String>) + Send + 'static) {
        let Link::Ready(engine) = &self.link else {
            return then(self, Err("The yt2md engine isn't running.".into()));
        };
        let engine = engine.clone();
        match self.handle.clone() {
            Some(handle) => {
                let work = move || {
                    let answer = engine.call(call);
                    handle.update(move |s, _| then(s, answer));
                };
                if rune::task::spawn("engine call", work).is_err() {
                    self.fail(format!("This {COMPUTER} is out of threads. Quit some apps and try again."));
                }
            }
            None => {
                let answer = engine.call(call);
                then(self, answer);
            }
        }
    }

    pub fn get(&mut self, path: impl Into<String>, then: impl FnOnce(&mut App, Result<Value, String>) + Send + 'static) {
        self.call(Call::Get(path.into()), then);
    }

    pub fn post(&mut self, path: impl Into<String>, body: Value, then: impl FnOnce(&mut App, Result<Value, String>) + Send + 'static) {
        self.call(Call::Post(path.into(), body), then);
    }

    /// For answers that only fill a page: keep the page and say what went wrong.
    fn fill(&mut self, path: &str, slot: fn(&mut App) -> &mut Value) {
        self.get(path, move |s, r| match r {
            Ok(v) => *slot(s) = v,
            Err(e) => s.fail(e),
        });
    }

    pub fn connected(&mut self, engine: Result<Engine, String>) {
        match engine {
            Ok(engine) => {
                self.link = Link::Ready(engine);
                self.refresh_library();
                self.fill("/subscriptions", |s| &mut s.subs);
                self.get("/setup", |s, r| {
                    if let Ok(v) = r {
                        let ready = v.get("llm").is_some_and(|l| flag(l, "ready"));
                        s.setup = v;
                        if !ready && s.route == Route::Library {
                            s.route = Route::Setup;
                        }
                    }
                });
                self.fill("/settings", |s| &mut s.settings);
                self.fill_edits_later();
            }
            Err(e) => self.link = Link::Down(e),
        }
    }

    fn fill_edits_later(&mut self) {
        self.get("/settings", |s, r| {
            if let Ok(v) = r {
                s.settings = v;
                s.fill_edits();
            }
        });
    }

    fn fill_edits(&mut self) {
        let Some(v) = self.settings.get("values") else { return };
        let of = |key: &str| {
            TextEdit::new(v.get(key).map_or(String::new(), |x| x.as_str().map_or_else(|| x.to_string(), str::to_owned)))
        };
        let keys = std::mem::take(&mut self.edits.keys);
        self.edits = Edits {
            keys,
            voice: of("tts_voice"),
            rate: of("tts_rate"),
            eleven_voice: of("elevenlabs_voice_id"),
            eleven_model: of("elevenlabs_model"),
        };
    }

    // ---- live status ----

    pub fn apply_status(&mut self, v: &Value) {
        self.total = num(v, "total") as i64;
        self.unread = num(v, "unread") as i64;
        let polling = flag(v, "polling");
        if polling != self.polling {
            self.polling = polling;
            self.fill("/subscriptions", |s| &mut s.subs);
        }
        let rev = st(v, "library_rev").to_owned();
        if rev != self.library_rev {
            self.library_rev = rev;
            self.refresh_library();
        }
        let rev = st(v, "ideas_rev").to_owned();
        if rev != self.ideas.rev {
            self.ideas.rev = rev;
            if self.route == Route::Ideas {
                self.load_ideas();
            }
        }
        if let Some(change) = v.get("model_change").filter(|c| !c.is_null()) {
            self.model_changed(change);
        }
        let jobs: Vec<Job> = list(v, "jobs").iter().map(Job::from).collect();
        let ended: Vec<Job> = if self.jobs_seen {
            let was_running = |id| self.jobs.iter().any(|j| j.id == id && j.running());
            jobs.iter().filter(|j| !j.running() && was_running(j.id)).cloned().collect()
        } else {
            Vec::new()
        };
        self.jobs = jobs;
        self.jobs_seen = true;
        self.load_covers();
        for job in ended {
            self.job_ended(&job);
        }
        if self.route == Route::Activity {
            self.load_activity();
        }
    }

    /// Says once that a recommended model has changed, and what that does to the cost.
    fn model_changed(&mut self, change: &Value) {
        if self.model_change == st(change, "id") {
            return;
        }
        self.model_change = st(change, "id").to_owned();
        let text = st(change, "text").to_owned();
        if self.handle.is_some() && !rune_notify::app_focused() && rune_notify::available() {
            let note = rune_notify::Notification::new("models", "yt2md changed a model").body(text.clone()).info("settings", "1");
            let _ = rune_notify::post(&note);
        }
        self.tell(text, Tone::Good, None);
        self.fill("/settings", |s| &mut s.settings);
        self.post("/model-change/seen", obj([]), |_, _| {});
    }

    fn job_ended(&mut self, job: &Job) {
        if self.reader.as_ref().is_some_and(|r| r.id == job.video_id) {
            self.reload_reader();
        }
        if job.error == "Cancelled" {
            return;
        }
        if job.kind == "idea" {
            return self.idea_ended(job);
        }
        let failed = job.failed();
        let title = if failed { format!("{} failed", job.what()) } else { format!("{} {}", job.what(), if job.kind == "backfill" { "finished" } else { "ready" }) };
        let open = (!failed && !job.video_id.is_empty()).then(|| job.video_id.clone());
        // A system notification only when the app isn't in front; otherwise a note inside it.
        if self.handle.is_some() && !rune_notify::app_focused() && rune_notify::available() {
            let mut note = rune_notify::Notification::new(format!("job-{}", job.id), title.clone()).body(job.name());
            if let Some(id) = &open {
                note = note.info("digest", id.clone());
            }
            let _ = rune_notify::post(&note);
        }
        let tone = if failed { Tone::Bad } else { Tone::Good };
        self.tell(format!("{title}: {}", job.name()), tone, open);
    }

    /// A finished run is read from the Ideas page, not from a digest, and most end with no
    /// idea: say which it was.
    fn idea_ended(&mut self, job: &Job) {
        let key = format!("job-{}", job.id);
        self.get("/ideas", move |s, r| {
            let Ok(page) = r else { return };
            let last = page.get("current").cloned().unwrap_or(Value::Null);
            let (title, detail, tone) = match st(&last, "status") {
                "ready" => ("An idea is ready".to_owned(), st(last.get("body").unwrap_or(&Value::Null), "title").to_owned(), Tone::Good),
                "nothing" => ("No idea this time".to_owned(), "Nothing was good enough to bring you.".to_owned(), Tone::Good),
                _ => ("The idea run stopped early".to_owned(), st(&last, "reason").to_owned(), Tone::Bad),
            };
            if s.handle.is_some() && !rune_notify::app_focused() && rune_notify::available() {
                let note = rune_notify::Notification::new(key, title.clone()).body(detail.clone()).info("ideas", "1");
                let _ = rune_notify::post(&note);
            }
            s.ideas.page = page;
            let words = if detail.is_empty() { title } else { format!("{title}: {detail}") };
            s.tell(words, tone, (s.route != Route::Ideas).then(|| OPEN_IDEAS.to_owned()));
        });
    }

    pub fn running_for(&self, id: &str, kind: &str) -> bool {
        self.jobs.iter().any(|j| j.running() && j.video_id == id && j.kind == kind)
    }

    /// Digests on their way into the library, and ones that failed in the last day, newest
    /// first and one per video.
    pub fn arriving(&self) -> Vec<&Job> {
        let mut seen = HashSet::new();
        let mut out: Vec<&Job> = self
            .jobs
            .iter()
            .filter(|j| j.kind == "digest" && seen.insert(j.video_id.as_str()))
            .filter(|j| {
                let stuck = j.failed() && j.error != "Cancelled" && now() - j.ended_at < 86400.0;
                j.running() || stuck && !self.put_away.contains(&j.id) && !self.digests.iter().any(|d| d.id == j.video_id)
            })
            .collect();
        out.sort_by_key(|j| !j.running());
        out
    }

    // ---- messages ----

    pub fn tell(&mut self, text: impl Into<String>, tone: Tone, open: Option<String>) {
        self.notices += 1;
        let id = self.notices;
        self.notice = Some(Notice { id, text: text.into(), tone, open });
        let Some(handle) = self.handle.clone() else { return };
        let stay = if tone == Tone::Bad { 12 } else { 6 };
        let _ = rune::task::spawn("notice timer", move || {
            std::thread::sleep(Duration::from_secs(stay));
            handle.update_if(move |s, _| {
                let mine = s.notice.as_ref().is_some_and(|n| n.id == id);
                if mine {
                    s.notice = None;
                }
                mine
            });
        });
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        self.tell(text, Tone::Bad, None);
    }

    // ---- library ----

    pub fn refresh_library(&mut self) {
        // Fetched whole and filtered here, so changing a filter is immediate.
        self.get("/library", |s, r| match r {
            Ok(v) => {
                s.digests = list(&v, "digests").iter().map(Digest::from).collect();
                s.loaded = true;
                s.load_covers();
                if let Some(r) = &mut s.reader {
                    if let Some(d) = s.digests.iter().find(|d| d.id == r.id) {
                        r.digest = d.clone();
                    }
                }
            }
            Err(e) => {
                s.loaded = true;
                s.fail(e);
            }
        });
        self.get("/topics", |s, r| {
            if let Ok(v) = r {
                s.topics = list(&v, "topics").iter().map(|t| (st(t, "topic").into(), num(t, "n_digests") as i64)).collect();
            }
        });
    }

    pub fn visible(&self) -> Vec<&Digest> {
        // A digest can be read before its panel is done. Until then it's above the cards.
        let above: Vec<_> = self.arriving().into_iter().take(ARRIVING_SHOWN).map(|j| &j.video_id).collect();
        let above = if matches!(self.filter, Filter::All | Filter::Unread) { above } else { Vec::new() };
        self.digests
            .iter()
            .filter(|d| !above.contains(&&d.id))
            .filter(|d| match &self.filter {
                Filter::All => !d.dismissed,
                Filter::Unread => !d.read && !d.dismissed,
                Filter::Saved => d.saved,
                Filter::Hidden => d.dismissed,
                Filter::Topic(t) => !d.dismissed && d.topics.contains(t),
            })
            .collect()
    }

    pub fn show_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.clear_search();
        self.leave_reader();
        self.route = Route::Library;
    }

    pub fn clear_search(&mut self) {
        self.search = TextEdit::new("");
        self.searched.clear();
        self.hits.clear();
    }

    /// Searches as you type, a moment after the last key.
    fn search_typed(&mut self, tx: &mut Tx) {
        const PAUSE: Duration = Duration::from_millis(250);
        let q = self.search.text.trim();
        if q == self.searched {
            return;
        }
        if q != self.typed.0 {
            self.typed = (q.to_owned(), Some(Instant::now()));
        }
        match self.typed.1 {
            Some(at) if at.elapsed() < PAUSE => tx.wake_after(PAUSE - at.elapsed()),
            _ => self.run_search(),
        }
    }

    pub fn run_search(&mut self) {
        let q = self.search.text.trim().to_owned();
        if q == self.searched {
            return;
        }
        self.searched = q.clone();
        if q.is_empty() {
            self.hits.clear();
            return;
        }
        self.get(format!("/search?q={}", encode(&q)), move |s, r| {
            if s.searched != q {
                return; // typed on since
            }
            match r {
                Ok(v) => {
                    s.hits = list(&v, "hits").iter().map(Hit::from).collect();
                    s.answered = q;
                }
                Err(e) => s.fail(e),
            }
        });
    }

    pub fn set_flag(&mut self, id: &str, name: &'static str, on: bool) {
        self.mark(id, name, on);
        let id = id.to_owned();
        self.post(format!("/digests/{id}/flags"), obj([(name, Value::from(on))]), move |s, r| {
            if let Err(e) = r {
                s.mark(&id, name, !on);
                s.fail(e);
            }
        });
    }

    fn mark(&mut self, id: &str, name: &str, on: bool) {
        let rows = self.digests.iter_mut().filter(|d| d.id == id);
        let open = self.reader.iter_mut().filter(|r| r.id == id).map(|r| &mut r.digest);
        for d in rows.chain(open) {
            match name {
                "read" => d.read = on,
                "saved" => d.saved = on,
                _ => d.dismissed = on,
            }
        }
    }

    // ---- reader ----

    pub fn open_digest(&mut self, id: &str, tab: Tab, seek: Option<f64>) {
        self.leave_reader();
        let digest = self.digests.iter().find(|d| d.id == id).cloned().unwrap_or_default();
        self.reader = Some(Reader {
            id: id.to_owned(),
            digest,
            tab,
            documents: HashMap::new(),
            base: PathBuf::new(),
            images: HashMap::new(),
            media: None,
            has_picture: true,
            converted: false,
            slides: None,
            audio: Vec::new(),
            audio_ready: HashMap::new(),
            estimates: HashMap::new(),
            has_transcript: false,
            transcript: None,
            error: None,
            loading: true,
            player: None,
            pending_seek: seek,
            tag: TextEdit::new(""),
            picture_sizes: HashMap::new(),
            blank: None,
            pictures_ready: 0,
            last_time: -1.0,
            last_frame: None,
            sound: None,
            sound_time: -1.0,
            words: HashMap::new(),
            file_name: String::new(),
            download: None,
        });
        self.route = Route::Reader;
        self.reader_from = Route::Library;
        self.reload_reader();
        if tab == Tab::Transcript {
            self.load_transcript();
        }
    }

    pub fn leave_reader(&mut self) {
        // Dropping the player stops its sound.
        self.reader = None;
        self.deleting = false;
    }

    pub fn reload_reader(&mut self) {
        let Some(id) = self.reader.as_ref().map(|r| r.id.clone()) else { return };
        self.get(format!("/digests/{id}"), move |s, r| {
            let Some(reader) = s.reader.as_mut().filter(|x| x.id == id) else { return };
            let first = std::mem::replace(&mut reader.loading, false);
            let v = match r {
                Ok(v) => v,
                Err(e) => {
                    reader.error = Some(e);
                    return;
                }
            };
            reader.error = None;
            reader.digest = Digest::from(&v);
            let docs = v.get("documents");
            reader.documents = [Tab::Digest, Tab::Panel, Tab::Takeaway]
                .into_iter()
                .filter_map(|t| docs.map(|d| st(d, t.key())).filter(|x| !x.is_empty()).map(|x| (t.key(), x.to_owned())))
                .collect();
            let file = |key: &str| Some(st(&v, key)).filter(|p| !p.is_empty()).map(PathBuf::from);
            let media = file("media_path");
            // A playable copy has just replaced a file that wouldn't play.
            let replaced = media != reader.media && reader.player.take().is_some();
            reader.media = media;
            reader.has_picture = flag(&v, "media_has_picture");
            reader.converted = flag(&v, "media_is_copy");
            reader.slides = file("slides_path");
            reader.audio = v.get("audio_paths").and_then(Value::as_object).map_or(Vec::new(), |o| {
                o.iter().filter_map(|(k, p)| Some((k.to_string(), PathBuf::from(p.as_str()?)))).collect()
            });
            reader.estimates = v.get("estimates").and_then(Value::as_object).map_or(HashMap::new(), |o| {
                o.iter().filter_map(|(k, p)| Some((k.to_string(), p.as_f64()?))).collect()
            });
            reader.has_transcript = flag(&v, "has_transcript");
            reader.file_name = st(&v, "file_name").to_owned();
            reader.words = v.get("words").and_then(Value::as_object).map_or(HashMap::new(), |o| {
                o.iter().filter_map(|(k, n)| Some((k.to_string(), n.as_f64()? as u64))).collect()
            });
            let unread = !reader.digest.read;
            let local = reader.digest.local;
            reader.base = PathBuf::from(st(&v, "base_dir"));
            reader.picture_sizes = v.get("picture_sizes").and_then(Value::as_object).map_or(HashMap::new(), |o| {
                o.iter().filter_map(|(k, p)| Some((k.to_string(), picture_size(p)?))).collect()
            });
            s.load_images();
            if replaced {
                s.open_player();
            }
            if first {
                if local || s.reader.as_ref().is_some_and(|r| r.pending_seek.is_some() && r.media.is_some()) {
                    s.open_player();
                }
                if unread && s.handle.is_some() {
                    s.set_flag(&id, "read", true);
                }
            }
        });
    }

    /// Reads the pictures the library's cards show, away from the main thread.
    pub fn load_covers(&mut self) {
        if self.cache.is_none() {
            return;
        }
        // A digest's own picture wins over the one its job showed.
        let jobs = self.jobs.iter().filter(|j| j.running() || j.failed()).map(|j| (j.video_id.as_str(), j.cover.as_str()));
        // Only while they're on screen: they are many and large.
        let found = [&self.discover.feed, &self.discover.results].into_iter().filter(|_| self.route == Route::Discover);
        let found = found.filter_map(|r| r.as_ref()?.as_ref().ok()).flatten().map(|v| (v.id.as_str(), v.cover.as_str()));
        let wanted: HashMap<&str, &str> =
            found.chain(jobs).chain(self.digests.iter().map(|d| (d.id.as_str(), d.cover.as_str()))).filter(|(_, cover)| !cover.is_empty()).collect();
        // Discover's copy is the same picture: changing it would leave the card blank for a moment.
        let same = |path: &str| std::path::Path::new(path).parent().is_some_and(|p| p.ends_with("cache/discover"));
        self.covers.retain(|id, (path, _)| wanted.get(id.as_str()).is_some_and(|w| *w == path.as_str() || same(path)));
        let missing: Vec<(String, String)> =
            wanted.into_iter().filter(|(id, _)| !self.covers.contains_key(*id)).map(|(id, cover)| (id.to_owned(), cover.to_owned())).collect();
        if missing.is_empty() {
            return;
        }
        let read = move || missing.into_iter().filter_map(|(id, path)| std::fs::read(&path).ok().map(|b| (id, path, Arc::<[u8]>::from(b)))).collect::<Vec<_>>();
        match self.handle.clone() {
            Some(handle) => {
                // Without a thread the cards keep their drawn covers.
                let _ = rune::task::spawn("read covers", move || {
                    let found = read();
                    handle.update(move |s, _| s.keep_covers(found));
                });
            }
            None => self.keep_covers(read()),
        }
    }

    fn keep_covers(&mut self, found: Vec<(String, String, Arc<[u8]>)>) {
        let Some(cache) = &self.cache else { return };
        for (id, path, bytes) in found {
            // As large as the largest card draws it, on a double-density screen.
            let image = cache.load_resized(bytes, [400.0, 225.0], 2.0, rune::SurfaceFit::Fill);
            self.covers.insert(id, (path, image));
        }
    }

    /// Decodes the pictures the open documents show. Only files inside the digest's own
    /// folder: the text comes from a language model and may name anything.
    pub fn load_images(&mut self) {
        let (Some(cache), Some(reader)) = (&self.cache, &mut self.reader) else { return };
        let Ok(root) = reader.base.canonicalize() else { return };
        reader.blank.get_or_insert_with(|| cache.rgba(1, 1, vec![0; 4]));
        for src in reader.documents.values().flat_map(|d| image_paths(d)).collect::<Vec<_>>() {
            if reader.images.contains_key(&src) {
                continue;
            }
            let bytes = root.join(&src).canonicalize().ok().filter(|p| p.starts_with(&root)).and_then(|p| std::fs::read(p).ok());
            if let Some(bytes) = bytes {
                let image = cache.load(Arc::<[u8]>::from(bytes));
                // Ready to draw before it's scrolled to, or it would be blank for a frame or two.
                image.warm();
                reader.images.insert(src, image);
            }
        }
    }

    pub fn load_transcript(&mut self) {
        let Some(id) = self.reader.as_ref().filter(|r| r.transcript.is_none()).map(|r| r.id.clone()) else { return };
        self.get(format!("/digests/{id}/transcript"), move |s, r| {
            let Some(reader) = s.reader.as_mut().filter(|x| x.id == id) else { return };
            match r {
                Ok(v) => {
                    reader.transcript =
                        Some(list(&v, "blocks").iter().map(|b| Block { start: num(b, "start"), text: st(b, "text").into() }).collect());
                }
                Err(e) => {
                    reader.transcript = Some(Vec::new());
                    s.fail(e);
                }
            }
        });
    }

    pub fn show_tab(&mut self, tab: Tab) {
        if let Some(r) = &mut self.reader {
            r.tab = tab;
        }
        if tab == Tab::Transcript {
            self.load_transcript();
        }
    }

    pub fn open_player(&mut self) {
        let waker = self.waker.clone();
        let Some(r) = &mut self.reader else { return };
        let Some(media) = r.media.as_ref().filter(|_| r.player.is_none()) else { return };
        let source: rune::MediaSource = media.clone().into();
        let player = if r.has_picture { Player::new(source) } else { Player::audio(source) };
        if let Some(waker) = waker {
            player.set_waker(waker);
        }
        r.player = Some(player);
    }

    /// Goes to a moment: in the player when the file is on this computer, else on YouTube.
    pub fn seek(&mut self, at: f64, tx: &mut Tx) {
        self.open_player();
        let Some(r) = &mut self.reader else { return };
        if let Some(player) = &r.player {
            if let Some(voice) = r.voice() {
                voice.pause();
            }
            if matches!(player.state(), PlayerState::Loading | PlayerState::Failed(_)) {
                r.pending_seek = Some(at);
            } else {
                player.seek(at);
                player.play();
            }
            tx.wake_after(Duration::from_millis(16));
        } else if !r.digest.local {
            let url = format!("https://www.youtube.com/watch?v={}&t={}s", encode(&r.id), at as u64);
            let _ = tx.open_url(&url);
        } else {
            self.fail("The recording's file is no longer in the library.");
        }
    }

    pub fn follow(&mut self, url: &str, tx: &mut Tx) {
        if let Some(at) = url.strip_prefix("yt2md:seek/").and_then(|t| t.parse().ok()) {
            self.seek(at, tx);
        } else if let Some(n) = url.strip_prefix("yt2md:source/").and_then(|n| n.parse().ok()) {
            self.open_source(n);
        } else if url.starts_with("https://") || url.starts_with("http://") {
            let _ = tx.open_url(url);
        }
    }

    pub fn toggle_play(&mut self, which: Which, tx: &mut Tx) {
        let Some(r) = &self.reader else { return };
        let Some(p) = which(r) else { return };
        if p.is_playing() {
            p.pause();
        } else {
            // One at a time: the recording and a voice reading its digest don't mix.
            for other in [r.video(), r.voice()].into_iter().flatten().filter(|o| o.is_playing()) {
                other.pause();
            }
            p.play();
        }
        tx.wake_after(Duration::from_millis(16));
    }

    /// Plays a spoken text from its start.
    pub fn play_sound(&mut self, part: Tab, tx: &mut Tx) {
        let waker = self.waker.clone();
        let Some(r) = &mut self.reader else { return };
        let Some((_, path)) = r.audio.iter().find(|(name, _)| name == part.key()) else { return };
        let player = Player::audio(rune::MediaSource::from(path.clone()));
        if let Some(waker) = waker {
            player.set_waker(waker);
        }
        r.sound = Some((part, player));
        self.toggle_play(Reader::voice, tx);
    }

    // ---- one Markdown file for other programs ----

    pub fn open_download(&mut self) {
        if let Some(r) = &mut self.reader {
            r.download = Some(Tab::TEXTS.into_iter().filter(|t| r.words.contains_key(t.key())).collect());
        }
    }

    pub fn close_download(&mut self) {
        if let Some(r) = &mut self.reader {
            r.download = None;
        }
    }

    pub fn tick_download(&mut self, part: Tab) {
        let Some(chosen) = self.reader.as_mut().and_then(|r| r.download.as_mut()) else { return };
        match chosen.iter().position(|t| *t == part) {
            Some(at) => drop(chosen.remove(at)),
            None => chosen.push(part),
        }
    }

    /// The engine's address for the open digest as Markdown, and the ticked parts.
    fn download_call(&self) -> Option<(String, Value)> {
        let r = self.reader.as_ref()?;
        let parts = r.download.as_ref()?.iter().map(|t| Value::from(t.key())).collect::<Vec<_>>();
        Some((format!("/digests/{}/markdown", r.id), Value::from(parts)))
    }

    pub fn save_download(&mut self, path: PathBuf) {
        let Some((url, parts)) = self.download_call() else { return };
        self.close_download();
        let body = obj([("parts", parts), ("path", Value::from(path.to_string_lossy().into_owned()))]);
        self.post(url, body, |s, r| match r {
            Ok(v) => s.tell(format!("Saved {}.", crate::os::file_name(st(&v, "path"))), Tone::Good, None),
            Err(e) => s.fail(format!("The file wasn't saved: {e}")),
        });
    }

    pub fn copy_download(&mut self) {
        let Some((url, parts)) = self.download_call() else { return };
        self.close_download();
        self.post(url, obj([("parts", parts)]), |s, r| match r {
            Ok(v) => {
                let text = st(&v, "markdown").to_owned();
                let Some(handle) = s.handle.clone() else { return };
                handle.update(move |_, tx| {
                    tx.copy_then(text, |s: &mut App, done, _| match done {
                        Ok(_) => s.tell("Copied. Paste it wherever you need it.", Tone::Good, None),
                        Err(e) => s.fail(format!("Nothing was copied: {e}")),
                    });
                });
            }
            Err(e) => s.fail(e),
        });
    }

    /// Whether pictures have been decoded since the page was last built. Decoding only wakes
    /// the app; the page is built again when `poll` returns true.
    fn pictures_arrived(&mut self) -> bool {
        let covers = self.covers.values().filter(|(_, i)| i.is_ready()).count();
        let more = std::mem::replace(&mut self.covers_ready, covers) != covers;
        let Some(r) = &mut self.reader else { return more };
        let ready = r.images.values().filter(|i| i.is_ready()).count();
        std::mem::replace(&mut r.pictures_ready, ready) != ready || more
    }

    /// Runs on each wake: moves the video's clock on, and performs a waiting jump.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        self.search_typed(tx);
        let arrived = self.pictures_arrived();
        let Some(r) = &mut self.reader else { return arrived };
        let mut arrived = arrived;
        if let Some((_, voice)) = &r.sound {
            if voice.is_playing() || voice.is_seeking() {
                tx.wake_after(Duration::from_millis(100));
            }
            let time = voice.time();
            arrived |= (time - r.sound_time).abs() > 1e-3;
            r.sound_time = time;
        }
        let Some(player) = &r.player else { return arrived };
        if !matches!(player.state(), PlayerState::Loading | PlayerState::Failed(_)) {
            if let Some(at) = r.pending_seek.take() {
                player.seek(at);
                player.play();
            }
        }
        if player.is_playing() || player.is_seeking() {
            tx.wake_after(Duration::from_millis(33));
        }
        let (time, frame) = (player.time(), player.presented_time());
        let changed = (time - r.last_time).abs() > 1e-3 || frame != r.last_frame;
        r.last_time = time;
        r.last_frame = frame;
        changed || arrived
    }

    pub fn generate(&mut self, kind: &str) {
        let Some(id) = self.reader.as_ref().map(|r| r.id.clone()) else { return };
        self.post(format!("/digests/{id}/generate"), obj([("kind", Value::from(kind))]), |s, r| s.asked(r));
    }

    pub fn change_tags(&mut self, add: Option<String>, remove: Option<String>) {
        let Some(id) = self.reader.as_ref().map(|r| r.id.clone()) else { return };
        let one = |t: Option<String>| Value::from(t.into_iter().collect::<Vec<_>>());
        self.post(format!("/digests/{id}/tags"), obj([("add", one(add)), ("remove", one(remove))]), move |s, r| {
            match r {
                Ok(_) => {
                    if let Some(r) = s.reader.as_mut().filter(|r| r.id == id) {
                        r.tag = TextEdit::new("");
                    }
                    s.refresh_library();
                    s.reload_reader();
                }
                Err(e) => s.fail(e),
            }
        });
    }

    pub fn delete_open(&mut self) {
        let Some((id, title)) = self.reader.as_ref().map(|r| (r.id.clone(), r.digest.title.clone())) else { return };
        self.leave_reader();
        self.route = Route::Library;
        self.post(format!("/digests/{id}/delete"), obj([("confirm", Value::from(true))]), move |s, r| {
            match r {
                Ok(_) => s.tell(format!("Deleted “{title}”"), Tone::Good, None),
                Err(e) => s.fail(e),
            }
            s.refresh_library();
        });
    }

    // ---- adding ----

    pub fn open_add(&mut self, picks: Vec<Pick>) {
        if !self.add.open {
            self.add = Add { open: true, run: self.add.run + 1, ..Add::default() };
        }
        self.load_usual();
        self.add.link.focused = picks.is_empty();
        self.add.picks.extend(picks);
        self.price_picks();
    }

    fn load_usual(&mut self) {
        self.get("/estimate", |s, r| {
            if let Ok(v) = r {
                s.usual = v;
            }
        });
    }

    pub fn add_files(&mut self, files: &[PathBuf]) {
        let picks = files.iter().map(|p| Pick { url: String::new(), path: p.to_string_lossy().into_owned(), title: String::new(), plan: None, started: None });
        let picks = picks.collect();
        self.open_add(picks);
    }

    /// Prices every pick that has no price yet. Nothing starts or is copied here.
    pub fn price_picks(&mut self) {
        let run = self.add.run;
        for i in 0..self.add.picks.len() {
            let p = &self.add.picks[i];
            if p.plan.is_some() {
                continue;
            }
            let slides = self.add.slides && !p.path.is_empty();
            let body = obj([("url", Value::from(p.url.as_str())), ("path", Value::from(p.path.as_str())), ("slides", Value::from(slides))]);
            let same = (p.url.clone(), p.path.clone());
            self.post("/estimate", body, move |s, r| {
                if s.add.run != run {
                    return;
                }
                for p in s.add.picks.iter_mut().filter(|p| (p.url.as_str(), p.path.as_str()) == (same.0.as_str(), same.1.as_str())) {
                    p.plan = Some(r.clone());
                }
            });
        }
    }

    /// Starts the typed link. The engine starts it right away, or answers with what the
    /// user has to know first (the price, the budget, that it's here already).
    pub fn start_link(&mut self) {
        let url = self.add.link.text.trim().to_owned();
        if url.is_empty() || self.add.busy {
            return;
        }
        self.add.busy = true;
        self.add.picks.retain(|p| p.url != url && !(p.path.is_empty() && matches!(p.plan, Some(Err(_)))));
        let run = self.add.run;
        let body = obj([("url", Value::from(url.as_str())), ("quick", Value::from(true))]);
        self.post("/digest", body, move |s, r| {
            if s.add.run != run {
                return;
            }
            s.add.busy = false;
            let plan = match r {
                Ok(v) => match st(&v, "status") {
                    "ask" => Ok(v.get("estimate").cloned().unwrap_or(Value::Null)),
                    "blocked" => Err(st(&v, "reason").to_owned()),
                    _ => {
                        s.add.link = TextEdit::new("");
                        // Other things in the window still wait for an answer.
                        if s.add.open && !s.add.picks.iter().any(Pick::can_start) {
                            s.show_arriving();
                        }
                        return;
                    }
                },
                Err(e) => Err(e),
            };
            if plan.is_ok() {
                s.add.link = TextEdit::new(""); // a link that was refused stays, to be corrected
            }
            s.add.picks.push(Pick { url, path: String::new(), title: String::new(), plan: Some(plan), started: None });
        });
    }

    /// Closes the Add window on the library, where what was just added shows its progress.
    fn show_arriving(&mut self) {
        self.add.open = false;
        self.show_filter(Filter::All);
    }

    pub fn start_picks(&mut self) {
        let run = self.add.run;
        let ready: Vec<usize> = (0..self.add.picks.len()).filter(|&i| self.add.picks[i].can_start()).collect();
        self.add.busy = !ready.is_empty();
        let mut left = ready.len();
        for i in ready {
            left -= 1;
            let p = &self.add.picks[i];
            let slides = self.add.slides && !p.path.is_empty();
            let body = obj([
                ("url", Value::from(p.url.as_str())),
                ("path", Value::from(p.path.as_str())),
                ("slides", Value::from(slides)),
                ("confirm", Value::from(true)),
            ]);
            let last = left == 0;
            self.post("/digest", body, move |s, r| {
                if s.add.run != run {
                    return;
                }
                let outcome = r.and_then(|v| match st(&v, "status") {
                    "blocked" => Err(st(&v, "reason").to_owned()),
                    other => Ok(other.to_owned()),
                });
                if let Some(p) = s.add.picks.get_mut(i) {
                    p.started = Some(outcome);
                }
                if last {
                    s.add.busy = false;
                    let failed = s.add.picks.iter().any(|p| matches!(p.started, Some(Err(_))));
                    if !failed {
                        s.show_arriving();
                    }
                }
            });
        }
    }

    // ---- ask ----

    /// Sends the typed question. Asking the same one again while its answer is on the page
    /// does nothing: an answer costs money.
    pub fn ask_library(&mut self) {
        let q = self.ask.query.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if q.is_empty() || (self.ask.asked == q && !matches!(self.ask.answer, Some(Err(_)))) {
            return;
        }
        self.ask.asked = q.clone();
        self.ask.answer = None;
        self.post("/ask", obj([("question", Value::from(q.clone()))]), move |s, r| {
            if s.ask.asked == q {
                s.ask.answer = Some(r.map(|v| Answer::from(&v)));
            }
        });
    }

    pub fn clear_ask(&mut self) {
        self.ask = Ask::default();
    }

    /// Opens the passage an answer cites as `[n]`; back returns to the answer.
    pub fn open_source(&mut self, n: u64) {
        let Some(Ok(answer)) = &self.ask.answer else { return };
        let Some(hit) = answer.sources.iter().find(|p| p.n == n).map(|p| p.hit.clone()) else { return };
        let (tab, at) = hit.target();
        self.open_digest(&hit.id, tab, at);
        self.reader_from = Route::Ask;
    }

    // ---- discover ----

    /// Reads the subscriptions' newest videos. The engine reuses a recent answer unless
    /// `fresh`; what's on the page stays until the new list is here.
    pub fn load_feed(&mut self, fresh: bool) {
        if std::mem::replace(&mut self.discover.loading, true) {
            return;
        }
        self.get(if fresh { "/discover?fresh=1" } else { "/discover" }, |s, r| {
            let d = &mut s.discover;
            d.loading = false;
            match r {
                Ok(v) => {
                    d.sources = num(&v, "sources") as usize;
                    d.failed = list(&v, "failed").iter().map(|f| channel_name(st(f, "url")).to_owned()).collect();
                    d.feed = Some(Ok(list(&v, "videos").iter().map(Found::from).collect()));
                }
                Err(e) if matches!(d.feed, Some(Ok(_))) => s.fail(e),
                Err(e) => d.feed = Some(Err(e)),
            }
            s.load_covers();
        });
    }

    pub fn search_youtube(&mut self) {
        let q = self.discover.query.text.trim().to_owned();
        if q.is_empty() {
            return self.leave_results();
        }
        // A pasted link isn't something to search for.
        if q.contains("youtube.com/") || q.contains("youtu.be/") {
            self.discover.query = TextEdit::new("");
            self.open_add(Vec::new());
            self.add.link = TextEdit::new(&q);
            self.add.link.focused = true;
            return;
        }
        if self.discover.searched == q && !matches!(self.discover.results, Some(Err(_))) {
            return;
        }
        self.discover.searched = q.clone();
        self.discover.results = None;
        self.get(format!("/discover/search?q={}", encode(&q)), move |s, r| {
            if s.discover.searched == q {
                s.discover.results = Some(r.map(|v| list(&v, "videos").iter().map(Found::from).collect()));
                s.load_covers();
            }
        });
    }

    /// Back from a search to the subscriptions' videos.
    pub fn leave_results(&mut self) {
        self.discover.query = TextEdit::new("");
        self.discover.searched.clear();
        self.discover.results = None;
        self.load_covers();
    }

    pub fn stage(&self, id: &str) -> Stage<'_> {
        let job = self.jobs.iter().find(|j| j.kind == "digest" && j.video_id == id);
        if self.digests.iter().any(|d| d.id == id) {
            return Stage::Here;
        }
        match job {
            Some(j) if j.running() => Stage::Running(j),
            _ if self.discover.starting.get(id).is_some_and(|&before| before == job.map_or(0, |j| j.id)) => Stage::Starting,
            Some(j) if j.failed() && j.error != "Cancelled" => Stage::Failed(j),
            _ => Stage::New,
        }
    }

    /// Digests a found video. If there's something to decide first, the Add window asks.
    pub fn digest_found(&mut self, id: &str) {
        let shown = self.discover.shown().and_then(|r| r.as_ref().ok());
        let Some(v) = shown.into_iter().flatten().find(|v| v.id == id).cloned() else { return };
        if !matches!(self.stage(id), Stage::New | Stage::Failed(_)) {
            return;
        }
        let newest = self.jobs.iter().find(|j| j.kind == "digest" && j.video_id == id).map_or(0, |j| j.id);
        self.discover.starting.insert(v.id.clone(), newest);
        let body = obj([
            ("url", Value::from(v.url.as_str())),
            ("quick", Value::from(true)),
            ("duration_secs", v.duration.map_or(Value::Null, Value::from)),
        ]);
        self.post("/digest", body, move |s, r| {
            if !r.as_ref().is_ok_and(|a| st(a, "status") == "started") {
                s.discover.starting.remove(&v.id);
            }
            match r {
                Ok(a) if st(&a, "status") == "ask" => {
                    let plan = a.get("estimate").cloned().unwrap_or(Value::Null);
                    s.open_add(vec![Pick { url: v.url, path: String::new(), title: v.title, plan: Some(Ok(plan)), started: None }]);
                }
                Ok(a) => s.asked(Ok(a)),
                Err(e) => s.fail(e),
            }
        });
    }

    // ---- jobs ----

    pub fn job_action(&mut self, id: i64, action: &'static str) {
        self.post(format!("/jobs/{id}/{action}"), obj([]), |s, r| s.asked(r));
    }

    /// The engine's answer to "start this": it may have said no without that being an error.
    fn asked(&mut self, r: Result<Value, String>) {
        match r {
            Ok(v) if st(&v, "status") == "blocked" => self.fail(st(&v, "reason")),
            Ok(v) if st(&v, "status") == "exists" => self.tell("This is already in your library.", Tone::Good, None),
            Ok(_) => {}
            Err(e) => self.fail(e),
        }
    }

    pub fn show_log(&mut self, id: i64) {
        if self.job_log.as_ref().is_some_and(|(open, _)| *open == id) {
            self.job_log = None;
            return;
        }
        self.get(format!("/jobs/{id}"), move |s, r| match r {
            Ok(v) => s.job_log = Some((id, st(&v, "log").to_owned())),
            Err(e) => s.fail(e),
        });
    }

    /// Copy a failed job's error, log and versions, ready to paste into a message.
    pub fn copy_report(&mut self, id: i64) {
        self.get(format!("/jobs/{id}/report?app={}", env!("CARGO_PKG_VERSION")), |s, r| match r {
            Ok(v) => {
                let report = st(&v, "report").to_owned();
                let Some(handle) = s.handle.clone() else { return };
                handle.update(move |_, tx| {
                    tx.copy_then(report, |s: &mut App, done, _| match done {
                        Ok(_) => s.tell("Error details copied.", Tone::Good, None),
                        Err(e) => s.fail(format!("The error details weren't copied: {e}")),
                    });
                });
            }
            Err(e) => s.fail(e),
        });
    }

    // ---- the other pages ----

    pub fn go(&mut self, route: Route) {
        self.leave_reader();
        self.select = None;
        self.route = route;
        match route {
            Route::Subscriptions => self.fill("/subscriptions", |s| &mut s.subs),
            Route::Discover => {
                self.load_usual();
                self.load_feed(false);
            }
            Route::Activity => {
                self.load_activity();
                self.fill("/budget", |s| &mut s.budget);
            }
            Route::Settings => {
                self.fill_edits_later();
                self.login_item = Some(rune::login_item_status()).filter(|x| x.is_supported()).map(|x| x.is_enabled());
            }
            Route::Setup => self.fill("/setup", |s| &mut s.setup),
            Route::Ideas => self.load_ideas(),
            _ => {}
        }
    }

    // ---- ideas ----

    pub fn load_ideas(&mut self) {
        self.get("/ideas", |s, r| match r {
            Ok(v) => {
                s.ideas.page = v;
                s.ideas.error = None;
            }
            Err(e) => s.ideas.error = Some(e),
        });
    }

    /// Starts a run on the question the page shows, or with none when the engine is to choose.
    /// The engine checks the limits again and may say no.
    pub fn find_idea(&mut self) {
        let body = match self.ideas.next_question().map(|q| num(q, "id") as i64) {
            Some(question) => obj([("question_id", question.into())]),
            None if self.ideas.chooses() => obj([]),
            None => return,
        };
        if std::mem::replace(&mut self.ideas.starting, true) {
            return;
        }
        self.post("/ideas/run", body, |s, r| {
            s.ideas.starting = false;
            match r {
                Ok(v) if st(&v, "status") == "blocked" => s.fail(st(&v, "reason").to_owned()),
                Ok(_) => {
                    s.ideas.shown = None;
                    s.ideas.pick = None;
                }
                Err(e) => s.fail(e),
            }
            s.load_ideas();
        });
    }

    pub fn stop_idea(&mut self) {
        if let Some(job) = self.ideas.page.get("running").and_then(|r| num_opt(r, "job")) {
            self.job_action(job as i64, "cancel");
        }
    }

    /// Moves on to the active question after the one shown. Where the engine chooses, the
    /// first press picks the first question and the one after the last goes back to choosing.
    pub fn another_question(&mut self) {
        let ids: Vec<i64> = self.ideas.active().iter().map(|q| num(q, "id") as i64).collect();
        let now = self.ideas.next_question().map(|q| num(q, "id") as i64);
        let at = ids.iter().position(|id| Some(*id) == now);
        let can_choose = self.ideas.page.get("choose").and_then(Value::as_bool).unwrap_or(false);
        self.ideas.pick = match at {
            None => ids.first().copied(),
            Some(at) if can_choose && at + 1 == ids.len() => None,
            Some(at) => ids.get((at + 1) % ids.len().max(1)).copied(),
        };
    }

    pub fn show_idea(&mut self, id: i64) {
        self.ideas.changing = false;
        self.get(format!("/ideas/{id}"), |s, r| match r {
            Ok(v) => s.ideas.shown = Some(v),
            Err(e) => s.fail(e),
        });
    }

    pub fn show_latest_idea(&mut self) {
        self.ideas.shown = None;
        self.ideas.changing = false;
    }

    /// What the reader says about the idea on the page. The engine answers with the idea.
    fn say_of_idea(&mut self, what: &str, body: Value) {
        let Some(id) = self.ideas.idea().map(|i| num(i, "id") as i64) else { return };
        self.post(format!("/ideas/{id}/{what}"), body, |s, r| match r {
            Ok(v) => {
                if s.ideas.shown.is_some() {
                    s.ideas.shown = Some(v);
                }
                s.ideas.changing = false;
                s.ideas.note = TextEdit::new("");
                s.ideas.reaction = TextEdit::new("");
                s.load_ideas();
            }
            Err(e) => s.fail(e),
        });
    }

    pub fn answer_idea(&mut self, answer: String) {
        let note = self.ideas.note.text.trim().to_owned();
        self.say_of_idea("answer", obj([("answer", answer.into()), ("note", note.into())]));
    }

    pub fn idea_brought_up(&mut self) {
        let reaction = self.ideas.reaction.text.trim().to_owned();
        self.say_of_idea("brought-up", obj([("reaction", reaction.into())]));
    }

    pub fn settle_bet(&mut self, idea: i64, result: &'static str) {
        self.post(format!("/ideas/{idea}/bet"), obj([("result", result.into())]), |s, r| match r {
            Ok(_) => s.load_ideas(),
            Err(e) => s.fail(e),
        });
    }

    pub fn copy_idea_line(&mut self) {
        let Some(line) = self.ideas.idea().and_then(|i| i.get("body")).map(|b| st(b, "say_it").to_owned()) else { return };
        let Some(handle) = self.handle.clone() else { return };
        handle.update(move |_, tx| {
            tx.copy_then(line, |s: &mut App, done, _| match done {
                Ok(_) => s.tell("Copied.", Tone::Good, None),
                Err(e) => s.fail(format!("Nothing was copied: {e}")),
            });
        });
    }

    pub fn toggle_idea_part(&mut self, part: &'static str) {
        if !self.ideas.open.remove(part) {
            self.ideas.open.insert(part);
        }
    }

    /// Opens the box for a new question (0) or for changing one.
    pub fn edit_question(&mut self, id: i64) {
        let row = list(&self.ideas.page, "questions").iter().find(|q| num(q, "id") as i64 == id);
        let (text, why) = row.map_or(("", ""), |q| (st(q, "text"), st(q, "why")));
        self.ideas.question = TextEdit::new(text);
        self.ideas.why = TextEdit::new(why);
        self.ideas.editing = Some(id);
    }

    pub fn save_question(&mut self) {
        let Some(id) = self.ideas.editing else { return };
        let text = self.ideas.question.text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let why = self.ideas.why.text.trim().to_owned();
        let body = if id == 0 { obj([("text", text.into()), ("why", why.into())]) } else { obj([("id", id.into()), ("text", text.into()), ("why", why.into())]) };
        self.post("/ideas/questions", body, |s, r| match r {
            Ok(_) => {
                s.ideas.editing = None;
                s.load_ideas();
            }
            Err(e) => s.fail(e),
        });
    }

    /// Keep, pause, bring back or remove a question.
    pub fn change_question(&mut self, id: i64, key: &'static str, value: Value) {
        if self.ideas.pick == Some(id) {
            self.ideas.pick = None;
        }
        self.post("/ideas/questions", obj([("id", id.into()), (key, value)]), |s, r| match r {
            Ok(_) => s.load_ideas(),
            Err(e) => s.fail(e),
        });
    }

    pub fn add_idea_field(&mut self) {
        let text = self.ideas.field.text.trim().to_owned();
        if !text.is_empty() {
            self.ideas.field = TextEdit::new("");
            self.change_idea_fields("add", text);
        }
    }

    pub fn change_idea_fields(&mut self, how: &'static str, field: String) {
        self.post("/ideas/fields", obj([(how, vec![Value::from(field)].into())]), |s, r| match r {
            Ok(_) => s.load_ideas(),
            Err(e) => s.fail(e),
        });
    }

    pub fn load_activity(&mut self) {
        let status = ["all", "success", "failed"][self.runs_filter];
        self.fill(&format!("/activity?status={status}"), |s| &mut s.activity);
    }

    pub fn add_channel(&mut self) {
        let url = self.channel.text.trim().to_owned();
        if url.is_empty() || self.adding_channel {
            return;
        }
        self.adding_channel = true;
        self.post("/subscriptions", obj([("add", Value::from(url))]), |s, r| {
            s.adding_channel = false;
            match r {
                Ok(_) => {
                    s.channel = TextEdit::new("");
                    s.fill("/subscriptions", |s| &mut s.subs);
                }
                Err(e) => s.fail(e),
            }
        });
    }

    pub fn remove_channel(&mut self, url: &str) {
        self.post("/subscriptions", obj([("remove", Value::from(url))]), |s, r| {
            if let Err(e) = r {
                s.fail(e);
            }
            s.fill("/subscriptions", |s| &mut s.subs);
        });
    }

    pub fn set_interval(&mut self, hours: i64) {
        self.post("/schedule", obj([("poll_interval_hours", Value::from(hours))]), |s, r| {
            if let Err(e) = r {
                s.fail(e);
            }
            s.fill("/subscriptions", |s| &mut s.subs);
        });
    }

    pub fn check_now(&mut self) {
        self.post("/schedule/run", obj([]), |s, r| match r {
            Ok(v) if st(&v, "status") == "already_running" => s.tell("A check is already running", Tone::Good, None),
            Ok(_) => s.tell("Checking your subscriptions", Tone::Good, None),
            Err(e) => s.fail(e),
        });
    }

    pub fn plan_backfill(&mut self, url: &str) {
        self.route = Route::Backfill;
        self.backfill = Backfill { url: url.to_owned(), ..Backfill::default() };
        let url = url.to_owned();
        self.post("/backfill/plan", obj([("url", Value::from(url.as_str()))]), move |s, r| {
            if s.backfill.url != url {
                return;
            }
            match r {
                Ok(v) => s.backfill.plan = Some(v),
                Err(e) => s.backfill.error = Some(e),
            }
        });
    }

    /// How many videos the plan would digest.
    pub fn backfill_size(&self) -> usize {
        self.backfill.plan.as_ref().map_or(0, |p| list(p, "todo_ids").len())
    }

    /// The typed number must be the plan's own. The engine plans again and checks it too.
    pub fn backfill_confirmed(&self) -> bool {
        let n = self.backfill_size();
        n > 0 && self.backfill.count.text.trim() == n.to_string()
    }

    pub fn start_backfill(&mut self) {
        if !self.backfill_confirmed() || self.backfill.starting {
            return;
        }
        self.backfill.starting = true;
        let body = obj([
            ("url", Value::from(self.backfill.url.as_str())),
            ("confirm_count", Value::from(self.backfill.count.text.trim())),
        ]);
        self.post("/backfill/start", body, |s, r| {
            s.backfill.starting = false;
            match r {
                Ok(_) => s.go(Route::Jobs),
                Err(e) => s.backfill.error = Some(e),
            }
        });
    }

    pub fn save_setting(&mut self, key: &str, value: Value) {
        self.post("/settings", obj([(key, value)]), |s, r| {
            match r {
                Ok(v) => s.settings = v,
                Err(e) => s.fail(e),
            }
            s.fill_edits();
        });
    }

    /// Reads the providers' pricing pages again.
    pub fn check_prices(&mut self) {
        if std::mem::replace(&mut self.checking_prices, true) {
            return;
        }
        self.post("/settings/refresh-prices", obj([]), |s, r| {
            s.checking_prices = false;
            match r {
                Ok(v) => s.settings = v,
                Err(e) => s.fail(e),
            }
        });
    }

    /// Checks and saves the key typed for one provider, numbered as in `settings.api_keys`.
    pub fn save_key(&mut self, i: usize) {
        let key = self.edits.keys[i].text.trim().to_owned();
        let Some(provider) = list(&self.settings, "api_keys").get(i).map(|p| st(p, "id").to_owned()) else { return };
        if key.is_empty() || self.saving_key.is_some() {
            return;
        }
        self.saving_key = Some(i);
        let body = obj([("provider", Value::from(provider)), ("key", Value::from(key))]);
        self.post("/settings/api-key", body, move |s, r| {
            s.saving_key = None;
            match r {
                Ok(v) => {
                    s.settings = v;
                    s.edits.keys[i] = TextEdit::new("");
                    s.tell("API key saved", Tone::Good, None);
                    s.fill("/setup", |s| &mut s.setup);
                }
                Err(e) => s.fail(e),
            }
        });
    }

    pub fn set_login_item(&mut self, on: bool) {
        self.login_item = Some(on);
        let Some(handle) = self.handle.clone() else { return };
        let _ = rune::task::spawn("login item", move || {
            let result = rune::set_login_item(on);
            handle.update(move |s, _| match result {
                Ok(status) => s.login_item = Some(status.is_enabled()),
                Err(e) => {
                    s.login_item = Some(!on);
                    s.fail(format!("{SYSTEM} didn't change the login item: {e}"));
                }
            });
        });
    }
}

impl Pick {
    pub fn can_start(&self) -> bool {
        self.started.as_ref().is_none_or(Result::is_err)
            && matches!(&self.plan, Some(Ok(v)) if !flag(v, "exists") && !flag(v, "running")
                && st(v, "blocked").is_empty() && v.get("llm").is_some_and(|l| flag(l, "ready")))
    }

    pub fn cost(&self) -> f64 {
        match &self.plan {
            Some(Ok(v)) => num(v, "est_usd"),
            _ => 0.0,
        }
    }
}

/// How many videos on their way the library shows above its cards.
pub const ARRIVING_SHOWN: usize = 3;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_shows_what_is_on_its_way() {
        let job = |id: i64, video: &str, phase: &str, ended_at: f64| Job { id, video_id: video.into(), kind: "digest".into(), phase: phase.into(), ended_at, ..Job::default() };
        let mut s = App::new();
        s.jobs = vec![
            job(9, "failed", "error", now()),
            job(8, "again", "running", 0.0),
            job(7, "again", "error", now()), // tried again since
            job(6, "here", "error", now()),
            job(5, "old", "error", now() - 90_000.0),
            Job { error: "Cancelled".into(), ..job(4, "stopped", "error", now()) },
            Job { kind: "panel".into(), ..job(3, "other", "running", 0.0) },
            job(2, "ready", "done", now()),
        ];
        s.digests = vec![Digest { id: "here".into(), ..Digest::default() }];
        let ids = |s: &App| s.arriving().iter().map(|j| j.id).collect::<Vec<_>>();
        assert_eq!(ids(&s), [8, 9]);
        s.put_away.insert(9);
        assert_eq!(ids(&s), [8]);

        // Readable, but still being worked on: above the cards, not among them too.
        s.digests.push(Digest { id: "again".into(), saved: true, ..Digest::default() });
        let cards = |s: &App| s.visible().iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        assert_eq!(cards(&s), ["here"]);
        s.filter = Filter::Saved;
        assert_eq!(cards(&s), ["again"]);
        s.filter = Filter::All;
        s.jobs[1].phase = "done".into();
        assert_eq!(cards(&s), ["here", "again"]);
    }

    #[test]
    fn a_found_video_knows_how_far_it_is() {
        let job = |id: i64, video: &str, phase: &str, error: &str| Job { id, video_id: video.into(), kind: "digest".into(), phase: phase.into(), error: error.into(), ..Job::default() };
        let mut s = App::new();
        s.jobs = vec![job(5, "a", "running", ""), job(4, "a", "error", "x"), job(3, "b", "error", "x"), job(2, "c", "error", "Cancelled"), job(1, "d", "running", "")];
        s.digests = vec![Digest { id: "d".into(), ..Digest::default() }];
        assert!(matches!(s.stage("a"), Stage::Running(j) if j.id == 5));
        assert!(matches!(s.stage("b"), Stage::Failed(_)));
        assert!(matches!(s.stage("c"), Stage::New));
        assert!(matches!(s.stage("d"), Stage::Here));
        s.discover.starting.insert("b".into(), 3);
        assert!(matches!(s.stage("b"), Stage::Starting));
        s.jobs.insert(0, job(6, "b", "error", "again"));
        assert!(matches!(s.stage("b"), Stage::Failed(j) if j.id == 6));
    }

    /// The page is only built again when `poll` says so. Without that, a picture that
    /// finishes decoding after the text is shown stays missing.
    #[test]
    fn an_arriving_picture_rebuilds_the_page_once() {
        let cache = ImageCache::new(Arc::new(|| {}));
        let picture = cache.rgba(256, 144, vec![90; 256 * 144 * 4]);
        let mut s = App::new();
        s.open_digest("x", Tab::Digest, None);
        let r = s.reader.as_mut().unwrap();
        r.images.insert("a.jpg".into(), picture.clone());
        picture.wait().unwrap();
        assert!(s.pictures_arrived());
        assert!(!s.pictures_arrived());
    }

    #[test]
    fn another_question_steps_through_the_active_ones() {
        let mut s = App::new();
        s.ideas.page = rune_json::parse_owned(
            r#"{"next_question": 2, "questions": [{"id": 1, "status": "active"}, {"id": 2, "status": "active"}, {"id": 3, "status": "paused"}]}"#,
        )
        .unwrap();
        let next = |s: &App| s.ideas.next_question().map(|q| num(q, "id") as i64);
        assert_eq!(next(&s), Some(2));
        s.another_question();
        assert_eq!(next(&s), Some(1));
        s.another_question();
        assert_eq!(next(&s), Some(2));
        s.ideas.pick = Some(3); // paused since it was picked
        assert_eq!(next(&s), Some(2));
    }

    #[test]
    fn where_the_engine_chooses_no_question_is_next_until_one_is_picked() {
        let mut s = App::new();
        s.ideas.page = rune_json::parse_owned(
            r#"{"next_question": null, "choose": true, "questions": [{"id": 1, "status": "active"}, {"id": 2, "status": "active"}, {"id": 3, "status": "paused"}]}"#,
        )
        .unwrap();
        let next = |s: &App| s.ideas.next_question().map(|q| num(q, "id") as i64);
        assert!(s.ideas.chooses());
        assert_eq!(next(&s), None);
        s.another_question();
        assert_eq!(next(&s), Some(1));
        assert!(!s.ideas.chooses());
        s.another_question();
        assert_eq!(next(&s), Some(2));
        s.another_question(); // after the last one, back to letting it choose
        assert_eq!(next(&s), None);
        s.ideas.pick = Some(3); // a paused pick doesn't count as picked
        assert!(s.ideas.chooses());
    }
}
