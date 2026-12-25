//! Screens to render without a window: `yt2md-desktop --snap out.png --scene reader --settle`.
//! They talk to a real engine, so point `YT2MD_DATA` at a copy of a library first.

use crate::engine::{Call, Engine};
use crate::model::{Job, Tab, now};
use crate::state::*;

type Scene = (&'static str, fn(&mut App));

pub const ALL: &[Scene] = &[
    ("library", |s| start(s)),
    ("search", |s| {
        start(s);
        s.search = rune::TextEdit::new("harness");
        s.run_search();
    }),
    ("reader", |s| open(s, Tab::Digest)),
    ("panel", |s| open(s, Tab::Panel)),
    ("takeaway", |s| open(s, Tab::Takeaway)),
    ("transcript", |s| open(s, Tab::Transcript)),
    ("slides", |s| open(s, Tab::Slides)),
    ("audio", |s| open(s, Tab::Audio)),
    ("download", |s| {
        open(s, Tab::Digest);
        s.open_download();
    }),
    ("delete", |s| {
        open(s, Tab::Digest);
        s.deleting = true;
    }),
    ("add", |s| {
        start(s);
        s.open_add(Vec::new());
    }),
    ("add-files", |s| {
        start(s);
        let files: Vec<_> = std::env::var_os("YT2MD_SCENE_FILES").iter().flat_map(std::env::split_paths).collect();
        s.add_files(&files);
    }),
    ("jobs", |s| to(s, Route::Jobs)),
    ("arriving", |s| {
        start(s);
        pretend_jobs(s);
    }),
    ("arriving-empty", |s| {
        start(s);
        pretend_jobs(s);
        s.jobs.truncate(1);
        s.digests.clear();
    }),
    ("arriving-readable", |s| {
        start(s);
        pretend_jobs(s);
        s.jobs.truncate(1);
        s.jobs[0].video_id = s.digests.iter().find(|d| !d.read).map(|d| d.id.clone()).unwrap_or_default();
    }),
    ("arriving-jobs", |s| {
        to(s, Route::Jobs);
        pretend_jobs(s);
    }),
    ("add-here", |s| {
        start(s);
        s.open_add(Vec::new());
        // Made up: sending a link from here could start a digest that costs money.
        let plan = crate::model::obj([("video_id", "jNQXAC9IVRw".into()), ("exists", true.into())]);
        s.add.picks.push(Pick { url: "https://youtu.be/jNQXAC9IVRw".into(), path: String::new(), title: String::new(), plan: Some(Ok(plan)), started: None });
    }),
    ("ask", |s| to(s, Route::Ask)),
    ("ask-answer", |s| {
        to(s, Route::Ask);
        // Made up: a real answer costs money.
        s.ask.query = rune::TextEdit::new("What makes up an agent harness?");
        s.ask.asked = s.ask.query.text.clone();
        let id = s.digests.first().map(|d| d.id.clone()).unwrap_or_default();
        let source = |n: i64, section: &str, snippet: &str| {
            crate::model::obj([("n", n.into()), ("digest_id", id.clone().into()), ("title", "Agent harness clip".into()), ("section", section.into()), ("snippet", snippet.into())])
        };
        let made = crate::model::obj([
            ("status", "ok".into()),
            ("markdown", "A harness is everything around the model that turns it into an agent [[1]](yt2md:source/1). The talk names nine parts, among them the loop, the tools, memory and the permission checks [[2]](yt2md:source/2).\n\nThe panel pushed back on one point: the list treats evaluation as optional, and two of the experts argued it belongs in the core [[3]](yt2md:source/3).".into()),
            ("sources", vec![source(1, "overview", "…a concept widely used but rarely defined clearly…"), source(2, "transcript:95-180", "…so there are nine components, and the first is the loop itself…"), source(3, "panel:turn:4", "…I'd question leaving evaluation outside the harness…")].into()),
            ("cost_usd", 0.018.into()),
        ]);
        s.ask.answer = Some(Ok(crate::model::Answer::from(&made)));
    }),
    ("discover", |s| to(s, Route::Discover)),
    ("discover-search", |s| {
        to(s, Route::Discover);
        s.discover.query = rune::TextEdit::new("zero trust architecture");
        s.search_youtube();
        pretend_found(s);
    }),
    ("discover-long", |s| {
        start(s);
        s.route = Route::Discover;
        // Made up, like the one above.
        let llm = crate::model::obj([("ready", true.into())]);
        let plan = crate::model::obj([("est_usd", 0.62.into()), ("duration_secs", 42900.0.into()), ("basis", "your past videos".into()), ("long", true.into()), ("llm", llm)]);
        s.open_add(vec![Pick { url: "https://youtu.be/jNQXAC9IVRw".into(), path: String::new(), title: "A whole day of talks".into(), plan: Some(Ok(plan)), started: None }]);
    }),
    ("subscriptions", |s| to(s, Route::Subscriptions)),
    ("activity", |s| to(s, Route::Activity)),
    ("settings", |s| to(s, Route::Settings)),
    ("setup", |s| to(s, Route::Setup)),
    ("down", |s| s.link = Link::Down("It stopped while starting.".into())),
    ("notice", |s| {
        start(s);
        s.tell("Digest ready: Agent harness clip", Tone::Good, Some("x".into()));
    }),
];

fn start(s: &mut App) {
    s.connected(Engine::start());
    if let Link::Ready(engine) = &s.link {
        if let Ok(v) = engine.clone().call(Call::Get("/status?rev=&wait=0".into())) {
            s.apply_status(&v);
        }
    }
    s.route = Route::Library;
}

/// One video downloading, one being written and one that failed.
fn pretend_jobs(s: &mut App) {
    let job = |id: i64, title: &str, step: usize, doing: &str, percent: Option<f64>| Job {
        id,
        video_id: format!("pretend-{id}"),
        kind: "digest".into(),
        title: title.into(),
        phase: "running".into(),
        doing: doing.into(),
        step,
        steps: 4,
        percent,
        started_at: now() - 40.0,
        can_cancel: true,
        ..Job::default()
    };
    let cover = s.digests.iter().map(|d| d.cover.clone()).find(|c| !c.is_empty()).unwrap_or_default();
    s.jobs = vec![
        Job { cover, ..job(903, "From YOLO mode to zero trust: Building an agentic engineering control plane", 1, "Downloading", Some(42.0)) },
        job(902, "A talk whose digest is being written", 3, "Writing the digest", None),
        Job { phase: "error".into(), error: "DownloadError: ERROR: Private video. Sign in to watch.".into(), ended_at: now(), ..job(901, "A private video", 1, "", None) },
    ];
}

/// The first found videos downloading, failed, being asked for and in the library.
fn pretend_found(s: &mut App) {
    pretend_jobs(s);
    let ids: Vec<String> = s.discover.shown().and_then(|r| r.as_ref().ok()).into_iter().flatten().take(4).map(|v| v.id.clone()).collect();
    let [a, b, c, d] = &ids[..] else { return };
    s.jobs[0].video_id = a.clone();
    s.jobs[2].video_id = b.clone();
    s.discover.starting.insert(c.clone(), 0);
    s.digests.push(crate::model::Digest { id: d.clone(), ..Default::default() });
}

fn to(s: &mut App, route: Route) {
    start(s);
    s.go(route);
}

/// Opens `YT2MD_SCENE_DIGEST`, or the first digest that has a panel.
fn open(s: &mut App, tab: Tab) {
    start(s);
    let id = std::env::var("YT2MD_SCENE_DIGEST").ok().or_else(|| s.digests.first().map(|d| d.id.clone()));
    if let Some(id) = id {
        s.open_digest(&id, tab, None);
    }
}
