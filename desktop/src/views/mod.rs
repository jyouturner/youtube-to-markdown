//! The window: sidebar, page, dialogs and messages.

mod about;
mod activity;
mod add;
mod ask;
mod discover;
mod ideas;
mod jobs;
mod library;
mod reader;
mod settings;
mod setup;
mod subscriptions;
mod theme;

use rune::{Cx, El, Icon, Tx, col, el, row, text};
use rune_kit::shell::{Sidebar, SidebarRow, SidebarSection, SidebarToggle, SplitView, Toolbar};
use rune_kit::{Button, ButtonVariant, Callout, ControlSize, IconButton, IconButtonVariant, Kit, Spinner, Toast, ToastRegion, glyphs};

use crate::model::*;
use crate::state::*;

macro_rules! icon {
    ($id:ident, $name:literal, $body:literal) => {
        static $id: Icon = Icon { name: $name, view: 16.0, body: $body };
    };
}
icon!(LIBRARY, "yt-library", r##"<path d="M2.5 3v10M5.5 3v10M8.5 3.5l3.5 9.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"##);
icon!(UNREAD, "yt-unread", r##"<circle cx="8" cy="8" r="4.5" fill="none" stroke="currentColor" stroke-width="1.3"/><circle cx="8" cy="8" r="1.8" fill="currentColor"/>"##);
icon!(ASK, "yt-ask", r##"<path d="M3.2 3h9.6a1.4 1.4 0 0 1 1.4 1.4v5.4a1.4 1.4 0 0 1-1.4 1.4H8.4L5.2 13.8v-2.6H3.2a1.4 1.4 0 0 1-1.4-1.4V4.4A1.4 1.4 0 0 1 3.2 3z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/><path d="M6.7 6.1a1.4 1.4 0 1 1 1.9 1.3c-.4.2-.6.4-.6.8M8 9.4h.01" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"##);
icon!(BULB, "yt-bulb", r##"<path d="M8 1.8a4.2 4.2 0 0 0-2.5 7.6c.5.4.8.9.8 1.5v.4h3.4v-.4c0-.6.3-1.1.8-1.5A4.2 4.2 0 0 0 8 1.8zM6.4 13.6h3.2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"##);
icon!(COMPASS, "yt-compass", r##"<circle cx="8" cy="8" r="5.7" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M10.6 5.4L9.1 9.1L5.4 10.6L6.9 6.9z" fill="currentColor"/>"##);
icon!(PLAY, "yt-play", r##"<path d="M5 2.8v10.4a.6.6 0 0 0 .9.5l8-5.2a.6.6 0 0 0 0-1l-8-5.2a.6.6 0 0 0-.9.5z" fill="currentColor"/>"##);
icon!(PAUSE, "yt-pause", r##"<rect x="3.6" y="2.8" width="3.2" height="10.4" rx="1" fill="currentColor"/><rect x="9.2" y="2.8" width="3.2" height="10.4" rx="1" fill="currentColor"/>"##);
icon!(SLIDES, "yt-slides", r##"<rect x="2" y="3" width="12" height="8" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M8 11v2.5M5.5 13.5h5M5 6h4M5 8.2h6" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"##);
icon!(CHART, "yt-chart", r##"<path d="M3 13V8M8 13V3M13 13V6" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"##);
icon!(FEED, "yt-feed", r##"<path d="M3 12.5h.01M3 8a5 5 0 0 1 5 5M3 3.5A9.5 9.5 0 0 1 12.5 13" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"##);
icon!(SLIDERS, "yt-sliders", r##"<path d="M2.5 5h6M12.5 5h1M2.5 11h1M7.5 11h6" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><circle cx="10.5" cy="5" r="1.8" fill="none" stroke="currentColor" stroke-width="1.3"/><circle cx="5.5" cy="11" r="1.8" fill="none" stroke="currentColor" stroke-width="1.3"/>"##);

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let k = theme::kit(cx.system_dark());
    let frame = theme::frame(&k);
    let mut layer = Vec::new();
    let page = match (&s.link, s.route) {
        (Link::Starting, _) => middle(&k).child(Spinner::new().size(20.0).build(&k)).child(note(&k, "Starting yt2md")),
        (Link::Down(why), _) => down(&k, why),
        (_, Route::Library) => library::view(s, &k, cx.window_width() - s.sidebar.shown_width() - 16.0),
        (_, Route::Discover) => discover::view(s, &k, cx.window_width() - s.sidebar.shown_width() - 16.0),
        (_, Route::Ideas) => ideas::view(s, &k),
        (_, Route::Ask) => ask::view(s, &k),
        (_, Route::Reader) => reader::view(s, &k, &mut layer),
        (_, Route::Jobs) => jobs::view(s, &k),
        (_, Route::Subscriptions) => subscriptions::view(s, &k, &mut layer),
        (_, Route::Backfill) => subscriptions::backfill(s, &k),
        (_, Route::Activity) => activity::view(s, &k),
        (_, Route::Settings) => settings::view(s, &k, &mut layer),
        (_, Route::Setup) => setup::view(s, &k),
    };
    let page = page
        .on_drop_files(|s: &mut App, files, _| {
            s.drop_hover = false;
            s.add_files(files);
        })
        .on_drop_hover(|s: &mut App, over, _| s.drop_hover = over);
    let split = SplitView::new(page)
        .sidebar(&s.sidebar, |s: &mut App| &mut s.sidebar, sidebar(s, &frame))
        .toolbar(toolbar(s, &k))
        .titlebar_inset(cx.titlebar_inset())
        .frame_inset(8.0)
        .toolbar_in_panel()
        .sidebar_padding(10.0, 10.0)
        .sidebar_toggle(SidebarToggle::new().size(ControlSize::Large).past_lights(16.0).edge(18.0).gap(4.0).in_header())
        .reduced_motion(cx.is_reduced_motion())
        .build(&k);
    add::dialog(s, &k, &mut layer);
    about::dialog(s, &k, &mut layer);
    if s.drop_hover {
        layer.push(drop_sheet(&k));
    }
    if let Some(n) = &s.notice {
        layer.push(ToastRegion::new().pin(None, None, Some(20.0), Some(20.0)).toast(toast(n, &k)).build(&k));
    }
    rune_kit::root(split, layer)
}

fn toast(n: &Notice, k: &Kit) -> El {
    let title = match n.tone {
        Tone::Good => n.text.clone(),
        Tone::Bad => format!("Problem: {}", n.text),
    };
    let mut t = Toast::new(format!("notice-{}", n.id), title).wrap_title(true).on_close(|s: &mut App| s.notice = None);
    if let Some(id) = n.open.clone() {
        t = t.action(k, "Open", true, move |s: &mut App, _| {
            s.notice = None;
            if id == OPEN_IDEAS { s.go(Route::Ideas) } else { s.open_digest(&id, Tab::Digest, None) }
        });
    }
    t.build(k)
}

fn drop_sheet(k: &Kit) -> El {
    col()
        .key("drop-sheet")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(k.c.scrim)
        .child(
            col()
                .items_center()
                .gap(14.0)
                .px(44.0)
                .py(30.0)
                .radius(k.radius.xl)
                .fill(k.c.bg_base)
                .child(theme::pile(k, &glyphs::PLUS))
                .child(text("Drop to see what it would cost").font(title_font(k, 18.0)).color(k.c.text_base)),
        )
}

fn down(k: &Kit, why: &str) -> El {
    middle(k).child(
        col().w_full().max_w(460.0).child(
            Callout::danger()
                .title("The yt2md engine isn't running")
                .description(why)
                .action(button(k, "restart", "Start it again", ButtonVariant::Contrast, |s, _| crate::start_engine(s)))
                .build(k),
        ),
    )
}

fn toolbar(s: &App, k: &Kit) -> Toolbar {
    let mut bar = Toolbar::new();
    if s.route == Route::Reader || s.route == Route::Backfill {
        bar = bar.leading(
            IconButton::new(&glyphs::CHEVRON_LEFT)
                .variant(IconButtonVariant::GhostMuted)
                .label("Back")
                .on_press(|s: &mut App| {
                    let to = if s.route == Route::Backfill { Route::Subscriptions } else { s.reader_from };
                    s.go(to);
                })
                .build(k)
                .key("back"),
        );
    }
    let title = match s.route {
        Route::Library if !s.searched.is_empty() => "Search".to_owned(),
        Route::Library => match &s.filter {
            Filter::All => "Library".into(),
            Filter::Unread => "Unread".into(),
            Filter::Saved => "Saved".into(),
            Filter::Hidden => "Hidden".into(),
            Filter::Topic(t) => t.clone(),
        },
        Route::Discover => "Discover".into(),
        Route::Ideas => "Ideas".into(),
        Route::Ask => "Ask your library".into(),
        Route::Reader => String::new(),
        Route::Jobs => "Jobs".into(),
        Route::Subscriptions => "Subscriptions".into(),
        Route::Backfill => "Backfill".into(),
        Route::Activity => "Activity and costs".into(),
        Route::Settings => "Settings".into(),
        Route::Setup => "Setup".into(),
    };
    let trailing = if s.route == Route::Reader {
        reader::actions(s, k)
    } else {
        button(k, "add", "Add", ButtonVariant::Contrast, |s, _| s.open_add(Vec::new()))
    };
    bar.title(title).trailing(trailing)
}

fn sidebar(s: &App, k: &Kit) -> El {
    let here = |f: &Filter| s.route == Route::Library && s.searched.is_empty() && s.filter == *f;
    let filter = |key: &'static str, name: &str, icon: &'static Icon, count: Option<i64>, f: Filter| {
        let mut r = SidebarRow::new(name).icon(icon).height(30.0).selected(here(&f));
        if let Some(n) = count.filter(|n| *n > 0) {
            r = r.detail(n.to_string());
        }
        r.on_select(move |s: &mut App, _| s.show_filter(f.clone())).build(k).key(key)
    };
    let page = |key: &'static str, name: &str, icon: &'static Icon, route: Route| {
        SidebarRow::new(name)
            .icon(icon)
            .height(30.0)
            .selected(s.route == route || (route == Route::Subscriptions && s.route == Route::Backfill))
            .on_select(move |s: &mut App, _| s.go(route))
            .build(k)
            .key(key)
    };
    let hidden = s.digests.iter().any(|d| d.dismissed);
    let running = s.jobs.iter().filter(|j| j.running()).count();
    let mut jobs = SidebarRow::new("Jobs").icon(&glyphs::CLOCK).height(30.0).selected(s.route == Route::Jobs);
    if running > 0 {
        jobs = jobs.detail(format!("{running} running"));
    }
    let jobs = jobs.on_select(|s: &mut App, _| s.go(Route::Jobs)).build(k).key("nav-jobs");
    let mut bar = Sidebar::new()
        .label("yt2md")
        .inset(0.0)
        .row_gap(2.0)
        .child(filter("nav-library", "Library", &LIBRARY, Some(s.total), Filter::All))
        .child(filter("nav-unread", "Unread", &UNREAD, Some(s.unread), Filter::Unread))
        .child(filter("nav-saved", "Saved", &glyphs::STAR, None, Filter::Saved))
        .child(page("nav-ideas", "Ideas", &BULB, Route::Ideas))
        .child(page("nav-ask", "Ask", &ASK, Route::Ask))
        .child(page("nav-discover", "Discover", &COMPASS, Route::Discover))
        .child(jobs);
    if hidden {
        bar = bar.child(filter("nav-hidden", "Hidden", &glyphs::EYE_OFF, None, Filter::Hidden));
    }
    if !s.topics.is_empty() {
        let rows = s.topics.iter().map(|(name, n)| {
            let f = Filter::Topic(name.clone());
            SidebarRow::new(name.clone())
                .avatar(el().size(16.0, 16.0).center().child(el().size(11.0, 11.0).radius(4.0).fill(theme::pen_for(k, name).solid).border(1.0, k.c.text_base.alpha(0.25))))
                .detail(n.to_string())
                .height(28.0)
                .selected(here(&f))
                .on_select(move |s: &mut App, _| s.show_filter(f.clone()))
                .build(k)
                .key(format!("topic-{name}"))
        });
        bar = bar.section(SidebarSection::new("Topics").rows(rows));
    }
    bar.footer(
        col()
            .w_full()
            .gap(2.0)
            .child(page("nav-subscriptions", "Subscriptions", &FEED, Route::Subscriptions))
            .child(page("nav-activity", "Activity and costs", &CHART, Route::Activity))
            .child(page("nav-settings", "Settings", &SLIDERS, Route::Settings)),
    )
    .build(k)
}

// ---- shared pieces ----

/// A page that scrolls as one column of comfortable width.
pub fn page(key: &str) -> El {
    col().key(format!("page-{key}")).w_full().max_w(760.0).px(28.0).py(20.0).gap(20.0)
}

pub fn scrolling(key: &str, body: El) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shrink()
        .child(col().key(format!("scroll-{key}")).w_full().h_full().min_h(0.0).items_center().scroll(rune::ScrollSpec::default()).child(body))
}

pub fn middle(_: &Kit) -> El {
    col().w_full().h_full().center().gap(12.0).px(28.0)
}

pub fn note(k: &Kit, s: impl Into<String>) -> El {
    text(s.into()).font(k.ty.ui).color(k.c.text_muted).wrap()
}

pub fn heading(k: &Kit, s: impl Into<String>) -> El {
    text(s.into()).font(title_font(k, 15.0)).color(k.c.text_base)
}

pub fn title_font(k: &Kit, size: f32) -> rune::tok::TextStyle {
    rune::tok::TextStyle { size, line_height: size * 1.3, ..k.ty.body_medium }
}

/// A page with nothing on it yet.
pub fn blank(k: &Kit, glyph: &'static Icon, title: &str, body: &str) -> El {
    let mut c = middle(k).child(theme::pile(k, glyph)).child(text(title.to_owned()).font(title_font(k, 20.0)).color(k.c.text_base));
    if !body.is_empty() {
        c = c.child(note(k, body));
    }
    c
}

pub fn small(k: &Kit, s: impl Into<String>) -> El {
    text(s.into()).font(k.ty.small).color(k.c.text_muted)
}

pub fn button(k: &Kit, key: &str, label: impl Into<String>, v: ButtonVariant, f: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    Button::new(label.into()).variant(v).on_press(f).build(k).key(key.to_owned())
}

pub fn spacer() -> El {
    el().grow(1.0)
}

pub fn line(k: &Kit) -> El {
    el().w_full().h(1.0).fill(k.c.border_muted)
}

/// One bar per step: full when done, and the current one filling or, when nobody can say how
/// far along it is, moving.
pub fn steps(j: &Job, k: &Kit) -> El {
    let p = theme::pen(k, theme::SKY);
    row().w_full().gap(5.0).children((1..=j.steps).map(|n| {
        let value = match n.cmp(&j.step) {
            std::cmp::Ordering::Less => Some(1.0),
            std::cmp::Ordering::Equal => j.percent.map(|x| x as f32 / 100.0),
            std::cmp::Ordering::Greater => Some(0.0),
        };
        let bar = rune_kit::Progress::new(value).height(6.0).color(p.solid).track_color(k.c.text_base.alpha(0.13)).build(k);
        el().key(format!("step-{n}")).grow(1.0).w(0.0).child(bar)
    }))
}

/// Text that takes the row's spare width and ends in "…" when it doesn't fit.
pub fn stretch(e: El) -> El {
    row().grow(1.0).shrink().min_w(0.0).child(e)
}

/// A setting that's on or off: what it does on the left, the switch on the right.
pub fn switch(k: &Kit, key: &'static str, label: &str, detail: &str, on: bool, flip: fn(&mut App)) -> El {
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(stretch(
            col().w_full().gap(2.0).child(text(label.to_owned()).font(k.ty.ui_medium).color(k.c.text_base)).child(small(k, detail.to_owned()).wrap()),
        ))
        .child(rune_kit::Switch::new(on).key(key).label(label).hide_label().on_toggle(flip).build(k))
}
