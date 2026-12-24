//! The window: sidebar, page, dialogs and messages.

mod activity;
mod add;
mod jobs;
mod library;
mod reader;
mod settings;
mod setup;
mod subscriptions;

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
icon!(TAG, "yt-tag", r##"<path d="M6 2.5L4.5 13.5M11.5 2.5L10 13.5M2.5 6h11.5M2 10h11.5" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"##);
icon!(CHART, "yt-chart", r##"<path d="M3 13V8M8 13V3M13 13V6" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"##);
icon!(FEED, "yt-feed", r##"<path d="M3 12.5h.01M3 8a5 5 0 0 1 5 5M3 3.5A9.5 9.5 0 0 1 12.5 13" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"##);
icon!(SLIDERS, "yt-sliders", r##"<path d="M2.5 5h6M12.5 5h1M2.5 11h1M7.5 11h6" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><circle cx="10.5" cy="5" r="1.8" fill="none" stroke="currentColor" stroke-width="1.3"/><circle cx="5.5" cy="11" r="1.8" fill="none" stroke="currentColor" stroke-width="1.3"/>"##);

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let mut k = Kit::neutral(cx.system_dark());
    // The built-in "off" track is nearly the page's own colour.
    k.metrics.switch_look = Some(rune_kit::SwitchLook { track_border: 1.0, track_border_off: k.c.text_faint, ..rune_kit::SwitchLook::kit(&k) });
    let mut layer = Vec::new();
    let page = match (&s.link, s.route) {
        (Link::Starting, _) => middle(&k).child(Spinner::new().size(20.0).build(&k)).child(note(&k, "Starting yt2md")),
        (Link::Down(why), _) => down(&k, why),
        (_, Route::Library) => library::view(s, &k),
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
        .sidebar(&s.sidebar, |s: &mut App| &mut s.sidebar, sidebar(s, &k))
        .toolbar(toolbar(s, &k))
        .titlebar_inset(cx.titlebar_inset())
        .frame_inset(8.0)
        .toolbar_in_panel()
        .sidebar_padding(10.0, 10.0)
        .sidebar_toggle(SidebarToggle::new().size(ControlSize::Large).past_lights(16.0).edge(18.0).gap(4.0).in_header())
        .reduced_motion(cx.is_reduced_motion())
        .build(&k);
    add::dialog(s, &k, &mut layer);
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
            s.open_digest(&id, Tab::Digest, None);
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
        .child(col().px(28.0).py(20.0).radius(k.radius.lg).fill(k.c.bg_base).child(text("Drop to see what it would cost").font(k.ty.ui_medium).color(k.c.text_base)))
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
                    let to = if s.route == Route::Backfill { Route::Subscriptions } else { Route::Library };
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
        .child(jobs);
    if hidden {
        bar = bar.child(filter("nav-hidden", "Hidden", &glyphs::EYE_OFF, None, Filter::Hidden));
    }
    if !s.topics.is_empty() {
        let rows = s.topics.iter().map(|(name, n)| {
            let f = Filter::Topic(name.clone());
            SidebarRow::new(name.clone())
                .icon(&TAG)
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
    text(s.into()).font(k.ty.ui_medium).color(k.c.text_base)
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
