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
    ("ideas", |s| to(s, Route::Ideas)),
    ("ideas-ready", |s| pretend_ideas(s, "", "", "null", "null", "[]", "[]", QUESTIONS)),
    ("ideas-running", |s| pretend_ideas(s, "", "", RUNNING, "null", "[]", "[]", QUESTIONS)),
    ("ideas-idea", |s| pretend_ideas(s, "", "", "null", &an_idea("null"), EARLIER, BETS, QUESTIONS)),
    ("ideas-answered", |s| pretend_ideas(s, "", "", "null", &an_idea("\"bring_up\""), EARLIER, BETS, QUESTIONS)),
    ("ideas-note", |s| {
        // The link is a guess and the check left a note: neither stops the idea.
        let idea = an_idea("null")
            .replace(r#""sources":[5],"guess":false"#, r#""sources":[],"guess":true"#)
            .replace(r#""checker_note":null"#, r#""checker_note":{"familiar":true,"not_worth_saying":false,"why":"Anyone who has run a shop with a busy hour will have thought of this. What is new is the numbers from one-shop bakeries."}"#);
        pretend_ideas(s, "", "", "null", &idea, "[]", "[]", QUESTIONS);
    }),
    ("ideas-cut", |s| {
        // One sentence still said too much after the rewrite, so code took it out;
        // a disputed caveat stays, with what the check disputed.
        let idea = an_idea("null").replace(
            r#""checker_note":null"#,
            r#""checker_note":null,"cut":[{"field":"unproven","sentence":"Every bakery that tries a second till will keep it.","why":"No page follows a bakery for longer than one season."}],"disputed":[{"field":"unproven","sentence":"Nobody has published a before-and-after from a shop that made the change.","why":"One page that was read gives a before-and-after, though only for a single week."}]"#,
        );
        pretend_ideas(s, "", "", "null", &idea, "[]", "[]", QUESTIONS);
        s.ideas.open.extend(["cut"]);
    }),
    ("ideas-sources", |s| {
        pretend_ideas(s, "", "", "null", &an_idea("\"obvious\""), "[]", "[]", QUESTIONS);
        s.ideas.open.extend(["sources", "lost", "cost"]);
    }),
    ("ideas-nothing", |s| pretend_ideas(s, "", "", "null", NOTHING, EARLIER, "[]", QUESTIONS)),
    ("ideas-failed", |s| pretend_ideas(s, "", "", "null", FAILED, "[]", "[]", QUESTIONS)),
    ("ideas-blocked", |s| {
        pretend_ideas(s, "blocked", "Ideas have reached this month's $8.00 limit. It starts again on Jan 1.", "null", &an_idea("null"), EARLIER, "[]", QUESTIONS)
    }),
    ("ideas-empty", |s| pretend_ideas(s, "empty", "Start with a question you keep coming back to.", "null", "null", "[]", "[]", "[]")),
    ("ideas-first", |s| {
        pretend_ideas(s, "empty", "Start with a question you keep coming back to.", "null", "null", "[]", "[]", "[]");
        s.edit_question(0);
    }),
    ("ideas-no-key", |s| pretend_ideas(s, "no_key", "Ideas needs an Anthropic key.", "null", "null", "[]", "[]", QUESTIONS)),
    ("ideas-edit", |s| {
        pretend_ideas(s, "", "", "null", "null", "[]", "[]", QUESTIONS);
        s.edit_question(2);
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

// ---- the Ideas page, with invented questions and an invented idea: a real run costs money,
// and a real notebook is private ----

const QUESTIONS: &str = r#"[
 {"id":1,"text":"Why do neighbourhood bakeries run out of bread by noon and still throw bread away at closing?","why":"I keep seeing both on the same street.","status":"active","guess":false},
 {"id":2,"text":"What makes a tool library keep its members after the first year?","why":"","status":"active","guess":true},
 {"id":3,"text":"Do repair cafés change what people buy?","why":"A friend runs one and isn't sure.","status":"paused","guess":false}]"#;

const RUNNING: &str = r#"{"job":7,"question":"Why do neighbourhood bakeries run out of bread by noon and still throw bread away at closing?","step":2,"steps":5,"doing":"Reading 9 pages","spent_usd":0.31,"idea":4}"#;

const NOTHING: &str = r#"{"id":5,"question_id":2,"status":"nothing","claim":"","reason":"Two of the three sources were the same company's own posts, and the one test said nothing either way.","answer":null,"brought_up_at":null,"body":{"closest":"Tool libraries keep the members who borrow in their first two weeks."},"question":"What makes a tool library keep its members after the first year?","answer_label":"","sources":[],"lost":[],"bet":null,"spend":[],"cost_usd":0.74}"#;

const FAILED: &str = r#"{"id":6,"question_id":1,"status":"failed","claim":"","reason":"Anthropic's web search didn't answer after three tries.","answer":null,"brought_up_at":null,"body":{},"question":"Why do neighbourhood bakeries run out of bread by noon and still throw bread away at closing?","answer_label":"","sources":[],"lost":[],"bet":null,"spend":[],"cost_usd":0.12}"#;

const EARLIER: &str = r#"[
 {"id":4,"status":"ready","claim":"","title":"Bake to the afternoon, not the morning","question":"","started_at":NOW,"answer":null,"answer_label":"","brought_up_at":null,"cost_usd":1.28},
 {"id":3,"status":"nothing","claim":"","title":"","question":"What makes a tool library keep its members after the first year?","started_at":WEEK,"answer":null,"answer_label":"","brought_up_at":null,"cost_usd":0.74},
 {"id":2,"status":"ready","claim":"","title":"A late fee is a price, and people pay it","question":"","started_at":MONTH,"answer":"bring_up","answer_label":"I'd bring it up","brought_up_at":WEEK,"cost_usd":1.41},
 {"id":1,"status":"failed","claim":"","title":"","question":"Do repair cafés change what people buy?","started_at":MONTH,"answer":null,"answer_label":"","brought_up_at":null,"cost_usd":0.12}]"#;

const BETS: &str = r#"[
 {"idea_id":2,"text":"By the end of this month at least one of the three tool libraries I follow will have dropped its late fee.","ends_on":"2026-12-20","confidence":60,"result":"open","claim":"","due":true},
 {"idea_id":4,"text":"A bakery that moves a third of its baking to 2 pm will throw away less than half the bread it does now, within eight weeks.","ends_on":"2027-03-01","confidence":70,"result":"open","claim":"","due":false},
 {"idea_id":0,"text":"Two of the five repair cafés in town will still be open next winter.","ends_on":"2026-11-01","confidence":80,"result":"right","claim":"","due":false}]"#;

fn an_idea(answer: &str) -> String {
    r#"{"id":4,"question_id":1,"status":"ready","claim":"","reason":"","answer":ANSWER,"answer_note":"","brought_up_at":null,"reaction":"",
 "question":"Why do neighbourhood bakeries run out of bread by noon and still throw bread away at closing?","answer_label":"",
 "body":{"title":"Bake to the afternoon, not the morning",
  "say_it":"We don't bake too little or too much. We bake it all at five in the morning, for a day we can't see yet.",
  "claim":"A small bakery sells out and wastes bread on the same day because one early bake has to guess the whole day. A second, smaller bake after lunch removes most of both problems.",
  "changing":[{"text":"Small ovens that hold a part-baked loaf for hours have become cheap enough for a one-shop bakery.","sources":[1]},{"text":"More shops now publish what they throw away, so the pattern can be seen from outside.","sources":[2,3]}],
  "evidence":[{"text":"A bakery that wrote up its own numbers sold out of its main loaf before noon on four days in six, and binned a fifth of its bread on the other two.","sources":[2]},{"text":"A food-waste charity found the same two failures in the same shops, not in different ones.","sources":[3]}],
  "tested":{"did":"Ran a day of sales a thousand times with one bake, then with two.","shows":"With two bakes the shop both sold out less often and threw away less.","does_not_show":"Whether a baker can staff the second bake, or what it does to the taste.","made_up":"The sales figures were invented to have the same spread as the published ones."},
  "against":"A second bake means a second shift, and the wage may cost more than the bread saved.","against_sources":[4],
  "reply":"True for a shop with one baker. The published numbers come from shops with two or more, where the afternoon is already paid for.",
  "unproven":"Nobody has published a before-and-after from a shop that made the change.",
  "bet":"A bakery that moves a third of its baking to 2 pm will throw away less than half the bread it does now, within eight weeks.","bet_ends":"2027-03-01","bet_confidence":70,
  "said_already":"Supermarkets have done this for years. No one seems to have said it about one-shop bakeries.",
  "link":{"field":"queueing in shops","there":"Shops that opened a second till only at the busy hour cut both the queue and the idle time.","here":"A second, smaller bake at the busy hour should cut both the sell-outs and the waste.","sources":[5],"guess":false},
  "checker_note":null,
  "notes":[]},
 "sources":[
  {"n":5,"url":"https://example.org/tills","title":"What a second till did to our queue","host":"example.org","author":"D. Grocer","published":"2026-09-12","first_hand":true,"interest":"","used_for":"link","skipped_why":""},
  {"n":1,"url":"https://example.com/ovens","title":"What a holding oven costs now","host":"example.com","author":"A. Baker","published":"2026-12-02","first_hand":true,"interest":"Sells ovens","used_for":"evidence","skipped_why":""},
  {"n":2,"url":"https://example.org/our-numbers","title":"A year of what we sold and what we binned","host":"example.org","author":"","published":"2026-11-18","first_hand":true,"interest":"","used_for":"evidence","skipped_why":""},
  {"n":3,"url":"https://example.net/waste","title":"Where bread goes at closing time","host":"example.net","author":"","published":"","first_hand":false,"interest":"","used_for":"evidence","skipped_why":""},
  {"n":4,"url":"https://example.com/shifts","title":"The second shift nobody can afford","host":"example.com","author":"C. Miller","published":"2026-10-30","first_hand":true,"interest":"","used_for":"against","skipped_why":""},
  {"n":0,"url":"https://example.invalid/x","title":"","host":"example.invalid","author":"","published":"","first_hand":false,"interest":"","used_for":"skipped","skipped_why":"the page told the reader what to do"}],
 "lost":[{"claim":"Bakeries should take orders the night before.","why_lost":"A page that was read already makes the same claim (source 3): \"shops that take orders the night before throw away less\""}],
 "bet":null,
 "spend":[{"stage":"plan","calls":1,"usd":0.03,"unknown":0},{"stage":"read","calls":9,"usd":0.52,"unknown":0},{"stage":"think","calls":2,"usd":0.41,"unknown":0},{"stage":"write","calls":3,"usd":0.32,"unknown":1}],
 "cost_usd":1.28}"#
        .replace("ANSWER", answer)
}

/// Opens the Ideas page on an invented notebook.
#[allow(clippy::too_many_arguments)]
fn pretend_ideas(s: &mut App, why: &str, reason: &str, running: &str, current: &str, ideas: &str, bets: &str, questions: &str) {
    start(s);
    s.route = Route::Ideas;
    let text = format!(
        r#"{{"ready":{ready},"why":"{why}","reason":"{reason}","cap_usd":2.0,"month_cap_usd":8.0,"month_spent_usd":2.43,"typical_usd":1.55,
        "price_line":"Usually about $1.55, and never more than $2.00.","questions":{questions},"next_question":1,"ask_pause":null,
        "running":{running},"current":{current},"ideas":{ideas},"bets":{bets},
        "answers":[{{"key":"bring_up","label":"I'd bring it up"}},{{"key":"not_mine","label":"Good, not my topic"}},{{"key":"obvious","label":"Too obvious"}},{{"key":"unconvinced","label":"Not convinced"}}],
        "leaves":"What leaves this computer: your questions, the fields you know, the notes and your answers go to Anthropic. Search words go to Hacker News, arXiv and Anthropic's web search.",
        "fields":["running a market stall","queueing in shops"]}}"#,
        ready = why.is_empty(),
    );
    let text = text.replace("NOW", &format!("{:.0}", now() - 7200.0)).replace("WEEK", &format!("{:.0}", now() - 8.0 * 86400.0)).replace("MONTH", &format!("{:.0}", now() - 40.0 * 86400.0));
    s.ideas.page = rune_json::parse_owned(&text).expect("the made-up Ideas page is valid JSON");
}
