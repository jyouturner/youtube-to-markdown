//! Videos that aren't digests yet: a YouTube search, or the newest from the subscriptions.

use rune::{Color, El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Callout, Kit, Spinner, TextInput};

use super::library::{GAP, WIDEST, grid, picture};
use super::*;

pub fn view(s: &App, k: &Kit, room: f32) -> El {
    let d = &s.discover;
    let searching = !d.searched.is_empty();
    let search = TextInput::new(&d.query)
        .label("Search YouTube")
        .placeholder("Search YouTube")
        .on_edit(|s: &mut App| &mut s.discover.query)
        .on_submit(|s: &mut App, _| s.search_youtube())
        .build(k)
        .w_full()
        .key("discover-search");
    let mut bar = row()
        .w_full()
        .max_w(WIDEST)
        .px(28.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0).shrink().child(search))
        .child(button(k, "discover-go", "Search", ButtonVariant::Neutral, |s, _| s.search_youtube()));
    if searching {
        bar = bar.child(button(k, "discover-clear", "Clear", ButtonVariant::Ghost, |s, _| s.leave_results()));
    }
    let list = match d.shown() {
        None => middle(k)
            .child(Spinner::new().size(20.0).build(k))
            .child(note(k, if searching { "Searching YouTube" } else { "Looking for new videos" })),
        Some(Err(why)) => middle(k).child(
            col().w_full().max_w(460.0).child(
                Callout::danger()
                    .title("Couldn't reach YouTube")
                    .description(why.clone())
                    .action(button(k, "discover-retry", "Try again", ButtonVariant::Neutral, move |s, _| if searching { s.search_youtube() } else { s.load_feed(true) }))
                    .build(k),
            ),
        ),
        Some(Ok(videos)) if videos.is_empty() => nothing(s, k),
        Some(Ok(videos)) => scrolling(
            if searching { "discover-results" } else { "discover-feed" },
            page("discover")
                .max_w(WIDEST)
                .pt(8.0)
                .pb(28.0)
                .gap(GAP)
                .child(head(s, k))
                .children(grid(videos.iter().map(|v| card(s, v, k)).collect(), room)),
        ),
    };
    col().w_full().h_full().min_h(0.0).items_center().child(bar).child(list)
}

fn nothing(s: &App, k: &Kit) -> El {
    let d = &s.discover;
    if !d.searched.is_empty() {
        return middle(k).child(note(k, format!("YouTube found nothing for “{}”.", d.searched)));
    }
    let subscriptions = button(k, "discover-subscribe", "Open subscriptions", ButtonVariant::Contrast, |s, _| s.go(Route::Subscriptions));
    match (d.sources, d.failed.is_empty()) {
        (0, _) => blank(k, &COMPASS, "Find something worth reading", "Search YouTube, or subscribe to channels to see their new videos here.").child(subscriptions),
        (_, true) => blank(k, &COMPASS, "No videos yet", "Your subscriptions have nothing to show."),
        _ => blank(k, &COMPASS, "Your subscriptions couldn't be read", &d.failed.join(", ")).child(button(k, "discover-again", "Try again", ButtonVariant::Neutral, |s, _| s.load_feed(true))),
    }
}

/// What the list is, and what turning one of its videos into a digest costs.
fn head(s: &App, k: &Kit) -> El {
    let d = &s.discover;
    let title = if d.searched.is_empty() { "New from your subscriptions".to_owned() } else { format!("Results for “{}”", d.searched) };
    let mut words = col().w_full().gap(3.0).child(text(title).font(title_font(k, 18.0)).color(k.c.text_base).truncate());
    let usual = num(&s.usual, "est_usd");
    if usual >= 0.01 {
        words = words.child(small(k, format!("A digest usually costs about {}.", usd(usual))));
    }
    if d.searched.is_empty() && !d.failed.is_empty() {
        words = words.child(small(k, format!("Couldn't read {}.", d.failed.join(", "))).wrap());
    }
    let mut c = row().w_full().gap(12.0).items_center().child(stretch(words));
    if d.searched.is_empty() {
        c = c.child(
            Button::new("Refresh")
                .variant(if d.loading { ButtonVariant::Loading } else { ButtonVariant::Ghost })
                .disabled(d.loading)
                .on_press(|s: &mut App| s.load_feed(true))
                .build(k)
                .key("discover-refresh"),
        );
    }
    c
}

fn card(s: &App, v: &Found, k: &Kit) -> El {
    let pen = theme::pen_for(k, &v.channel);
    let url = v.url.clone();
    let mut face = picture(s, &v.id, pen, k);
    if let Some(secs) = v.duration {
        let badge = el().px(6.0).py(2.0).radius(6.0).fill(Color::BLACK.alpha(0.78)).child(text(clock(secs)).font(k.ty.small_medium).color(Color::WHITE));
        face = face.child(col().absolute(0.0, 0.0).w_full().h_full().padding(7.0).child(spacer()).child(row().w_full().child(spacer()).child(badge)));
    }
    let watch = col()
        .key(format!("watch-{}", v.id))
        .role("link")
        .label(format!("Watch {} on YouTube", v.title))
        .w_full()
        .gap(10.0)
        .radius(k.radius.md)
        .on_press(move |_: &mut App, tx: &mut Tx| {
            let _ = tx.open_url(&url);
        })
        .child(face)
        .child(
            col()
                .w_full()
                .px(6.0)
                .gap(5.0)
                .child(small(k, v.byline()).truncate())
                .child(text(v.title.clone()).font(title_font(k, 15.0)).color(k.c.text_base).wrap().max_lines(2)),
        );
    col()
        .key(format!("found-{}", v.id))
        .w(0.0)
        .grow(1.0)
        .padding(8.0)
        .gap(10.0)
        .radius(k.radius.lg)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_muted)
        .child(watch)
        .child(spacer())
        .child(row().w_full().min_h(32.0).px(6.0).pb(4.0).gap(8.0).items_center().child(foot(s, v, k)))
}

/// The button that makes the digest, or how far it is.
fn foot(s: &App, v: &Found, k: &Kit) -> El {
    let id = v.id.clone();
    let start = |label: &str, variant| button(k, &format!("found-start-{id}"), label, variant, { let id = id.clone(); move |s, _| s.digest_found(&id) });
    match s.stage(&v.id) {
        Stage::New => start("Digest", ButtonVariant::Neutral),
        Stage::Starting => row().gap(8.0).items_center().child(Spinner::new().size(14.0).build(k)).child(small(k, "Starting")),
        Stage::Running(j) => {
            let pen = theme::pen(k, theme::SKY);
            col().w_full().gap(6.0).child(steps(j, k)).child(text(j.now_doing()).font(k.ty.small_medium).color(pen.ink).truncate())
        }
        Stage::Failed(_) => row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(start("Try again", ButtonVariant::Neutral))
            .child(stretch(text("Failed").font(k.ty.small).color(k.c.danger.fg).truncate()))
            .child(button(k, &format!("found-why-{id}"), "Details", ButtonVariant::Ghost, |s, _| s.go(Route::Jobs))),
        Stage::Here => row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(button(k, &format!("found-open-{id}"), "Read", ButtonVariant::Contrast, move |s, _| s.open_digest(&id, Tab::Digest, None)))
            .child(small(k, "In your library")),
    }
}
