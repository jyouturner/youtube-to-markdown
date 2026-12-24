//! Screens to render without a window: `yt2md-desktop --snap out.png --scene reader --settle`.
//! They talk to a real engine, so point `YT2MD_DATA` at a copy of a library first.

use crate::engine::{Call, Engine};
use crate::model::Tab;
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
