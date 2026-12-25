use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{ButtonVariant, Kit, Spinner, TextInput, glyphs};

use super::*;

pub(super) const WIDEST: f32 = 1080.0;
pub(super) const GAP: f32 = 18.0;

/// The library as cards. `room` is the width of the page.
pub fn view(s: &App, k: &Kit, room: f32) -> El {
    let searching = !s.searched.is_empty();
    let list = if searching {
        hits(s, k)
    } else if !s.loaded {
        middle(k).child(Spinner::new().size(20.0).build(k))
    } else {
        let rows = s.visible();
        if rows.is_empty() { empty(s, k) } else { scrolling("library", cards(s, rows, k, room)) }
    };
    let search = TextInput::new(&s.search)
        .label("Search the library")
        .placeholder("Search titles, digests and transcripts")
        .on_edit(|s: &mut App| &mut s.search)
        .on_submit(|s: &mut App, _| s.run_search())
        .build(k)
        .w_full()
        .key("search");
    let mut bar = row().w_full().max_w(if searching { 760.0 } else { WIDEST }).px(28.0).py(8.0).gap(8.0).items_center().child(el().grow(1.0).shrink().child(search));
    if searching {
        bar = bar.child(button(k, "clear-search", "Clear", ButtonVariant::Ghost, |s, _| s.clear_search()));
    }
    let mut c = col().w_full().h_full().min_h(0.0).items_center().child(bar);
    if !searching && matches!(s.filter, Filter::All | Filter::Unread) {
        c = c.children(arriving(s, k, room));
    }
    c.child(list)
}

/// What's being added, above the cards so it stays in sight while they scroll.
fn arriving(s: &App, k: &Kit, room: f32) -> Option<El> {
    let jobs = s.arriving();
    if jobs.is_empty() {
        return None;
    }
    let mut c = col().key("arriving").w_full().max_w(WIDEST).px(28.0).pt(4.0).pb(10.0).gap(10.0).children(jobs.iter().take(ARRIVING_SHOWN).map(|j| arrival(s, j, k, room)));
    if jobs.len() > ARRIVING_SHOWN {
        let more = format!("{} more in Jobs", jobs.len() - ARRIVING_SHOWN);
        c = c.child(row().child(button(k, "arriving-more", more, ButtonVariant::Ghost, |s, _| s.go(Route::Jobs))));
    }
    Some(c)
}

fn arrival(s: &App, j: &Job, k: &Kit, room: f32) -> El {
    let id = j.id;
    let pen = if j.failed() { theme::pen(k, theme::PINK) } else { theme::pen(k, theme::SKY) };
    let mut words = col().grow(1.0).shrink().min_w(0.0).gap(7.0).child(text(j.name().to_owned()).font(title_font(k, 15.0)).color(k.c.text_base).truncate());
    if j.failed() {
        words = words.child(text(format!("Couldn't add this. {}", j.error)).font(k.ty.small).color(k.c.danger.fg).wrap().max_lines(2));
    } else {
        words = words.child(steps(j, k)).child(
            row()
                .w_full()
                .gap(8.0)
                .child(stretch(text(j.now_doing()).font(k.ty.small_medium).color(pen.ink).truncate()))
                .child(small(k, format!("Step {} of {}", j.step, j.steps))),
        );
    }
    let mut c = row()
        .key(format!("arrival-{id}"))
        .w_full()
        .padding(10.0)
        .gap(16.0)
        .items_center()
        .radius(k.radius.lg)
        .fill(pen.wash)
        .border(1.0, pen.solid.alpha(0.6))
        // In a small window the reason it failed matters more than the picture.
        .children((!j.failed() || room > 620.0).then(|| el().w(124.0).child(picture(s, &j.video_id, pen, k))))
        .child(words);
    if j.failed() {
        c = c.child(button(k, &format!("arrival-retry-{id}"), "Try again", ButtonVariant::Neutral, move |s, _| s.job_action(id, "retry")));
    }
    if j.running() && s.digests.iter().any(|d| d.id == j.video_id) {
        let video = j.video_id.clone();
        c = c.child(button(k, &format!("arrival-read-{id}"), "Read", ButtonVariant::Contrast, move |s, _| s.open_digest(&video, Tab::Digest, None)));
    }
    c = c.child(button(k, &format!("arrival-details-{id}"), "Details", ButtonVariant::Ghost, |s, _| s.go(Route::Jobs)));
    if j.failed() {
        c = c.child(
            IconButton::new(&glyphs::CLOSE)
                .variant(IconButtonVariant::GhostMuted)
                .label("Take off this page")
                .on_press(move |s: &mut App| {
                    s.put_away.insert(id);
                })
                .build(k)
                .key(format!("arrival-close-{id}")),
        );
    }
    c
}

fn cards(s: &App, mut rows: Vec<&Digest>, k: &Kit, room: f32) -> El {
    let mut c = page("library").max_w(WIDEST).pt(8.0).pb(28.0).gap(GAP);
    // The newest unread digest leads the whole library.
    if s.filter == Filter::All
        && let Some(i) = rows.iter().position(|d| !d.read)
    {
        c = c.child(up_next(s, rows.remove(i), k));
    }
    c.children(grid(rows.iter().map(|d| card(s, d, k)).collect(), room))
}

/// Cards in rows of as many as fit.
pub(super) fn grid(cards: Vec<El>, room: f32) -> Vec<El> {
    let columns = if room.min(WIDEST) >= 800.0 { 3 } else { 2 };
    let mut cards = cards.into_iter().peekable();
    let mut rows = Vec::new();
    while cards.peek().is_some() {
        let mut line = row().key(format!("row-{}", rows.len())).w_full().gap(GAP);
        for _ in 0..columns {
            line = line.child(cards.next().unwrap_or_else(|| el().w(0.0).grow(1.0)));
        }
        rows.push(line);
    }
    rows
}

/// What a digest's card is coloured by: its first topic, or itself.
fn pen_of(d: &Digest, k: &Kit) -> theme::Pen {
    theme::pen_for(k, d.topics.first().unwrap_or(&d.id))
}

fn title_of(d: &Digest) -> &str {
    if d.title.is_empty() { &d.id } else { &d.title }
}

/// The part both kinds of card share: what they open, say and do under the pointer.
fn pressable(e: El, d: &Digest, k: &Kit) -> El {
    let id = d.id.clone();
    e.key(format!("digest-{}", d.id))
        .role("button")
        .label(format!("{}{}", title_of(d), if d.read { "" } else { ", unread" }))
        .radius(k.radius.lg)
        .hover_border(pen_of(d, k).solid)
        .hover_scale(1.012)
        .press_scale(0.985)
        .on_press(move |s: &mut App| s.open_digest(&id, Tab::Digest, None))
}

/// The video's picture, or a drawn one while there is none.
pub(super) fn picture(s: &App, id: &str, p: theme::Pen, k: &Kit) -> El {
    let face = match s.covers.get(id).filter(|(_, i)| i.is_ready()) {
        Some((_, image)) => el().w_full().h_full().pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => el()
            .w_full()
            .h_full()
            .center()
            .fill(p.wash)
            .child(el().absolute(-24.0, -30.0).size(110.0, 110.0).radius(55.0).fill(p.solid.alpha(0.35)))
            .child(el().absolute_frac(0.7, 0.55).size(120.0, 120.0).radius(30.0).rotate(0.4).fill(p.solid.alpha(0.25)))
            .child(rune::icon(&PLAY, 34.0).color(p.ink)),
    };
    el().w_full().aspect_ratio(16.0 / 9.0).clip_rounded(k.radius.md).child(face)
}

fn cover(s: &App, d: &Digest, k: &Kit) -> El {
    let mut c = picture(s, &d.id, pen_of(d, k), k);
    if d.saved {
        c = c.child(el().absolute(8.0, 8.0).size(26.0, 26.0).center().radius(13.0).fill(theme::pen(k, theme::YELLOW).solid).child(rune::icon(&glyphs::STAR_FILLED, 14.0).color(theme::on_solid())));
    }
    c
}

fn chips(d: &Digest, k: &Kit, most: usize) -> El {
    row().w_full().gap(6.0).children(d.topics.iter().take(most).map(|t| el().shrink().min_w(0.0).child(theme::pill(k, theme::pen_for(k, t), t))))
}

fn card(s: &App, d: &Digest, k: &Kit) -> El {
    let mut words = col().w_full().px(6.0).pt(10.0).pb(6.0).gap(5.0);
    let mut by = row().w_full().gap(6.0).items_center();
    if !d.read {
        by = by.child(theme::tag(k, "New"));
    }
    words = words
        .child(by.child(stretch(small(k, d.byline()).truncate())))
        .child(text(title_of(d).to_owned()).font(title_font(k, 15.0)).color(k.c.text_base).wrap().max_lines(2));
    if !d.topics.is_empty() {
        words = words.child(el().h(2.0)).child(chips(d, k, 2));
    }
    let face = col()
        .w(0.0)
        .grow(1.0)
        .padding(8.0)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_muted)
        .child(cover(s, d, k))
        .child(words);
    pressable(face, d, k)
}

fn up_next(s: &App, d: &Digest, k: &Kit) -> El {
    let mut words = col()
        .grow(1.0)
        .w(0.0)
        .gap(10.0)
        .pr(12.0)
        .child(row().child(theme::tag(k, "Up next")))
        .child(text(title_of(d).to_owned()).font(title_font(k, 23.0)).color(k.c.text_base).wrap().max_lines(3))
        .child(small(k, d.byline()).truncate());
    if !d.topics.is_empty() {
        words = words.child(chips(d, k, 3));
    }
    let face = row()
        .w_full()
        .padding(12.0)
        .gap(22.0)
        .items_center()
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_muted)
        .child(el().w_frac(0.46).child(cover(s, d, k)))
        .child(words);
    pressable(face, d, k)
}

fn hits(s: &App, k: &Kit) -> El {
    if s.hits.is_empty() && s.answered != s.searched {
        return middle(k).child(Spinner::new().size(20.0).build(k));
    }
    if s.hits.is_empty() {
        return middle(k).child(note(k, format!("Nothing in the library matches “{}”.", s.searched)));
    }
    scrolling(
        "hits",
        page("hits").gap(0.0).py(4.0).children(s.hits.iter().enumerate().map(|(i, h)| {
            let (id, (tab, at)) = (h.id.clone(), h.target());
            col()
                .key(format!("hit-{i}"))
                .role("button")
                .label(h.title.clone())
                .w_full()
                .px(10.0)
                .py(10.0)
                .gap(4.0)
                .radius(k.radius.md)
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut App| s.open_digest(&id, tab, at))
                .child(text(h.title.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(h.snippet.clone()).font(k.ty.ui).color(k.c.text_muted).wrap())
                .child(small(k, h.place()))
        })),
    )
}

fn empty(s: &App, k: &Kit) -> El {
    match &s.filter {
        Filter::All if s.arriving().iter().any(|j| j.running()) => {
            blank(k, &PLAY, "Your first digest is on its way", "It shows up here when it's ready. You can add more meanwhile.")
        }
        Filter::All => blank(k, &PLAY, "Read your videos here", "Add a YouTube link or drop a recording on this window. Or follow channels, and their new videos arrive here to read.")
            .child(
                row().gap(8.0)
                    .child(button(k, "add-first", "Add a video", ButtonVariant::Contrast, |s, _| s.open_add(Vec::new())))
                    .child(button(k, "follow-first", "Follow a channel", ButtonVariant::Neutral, |s, _| s.go(Route::Subscriptions))),
            ),
        Filter::Unread if s.arriving().iter().any(|j| s.digests.iter().any(|d| d.id == j.video_id && !d.read)) => {
            blank(k, &glyphs::CHECK, "Nothing else unread", "New digests show up here until you open them.")
        }
        Filter::Unread => blank(k, &glyphs::CHECK, "Nothing unread", "New digests show up here until you open them."),
        Filter::Saved => blank(k, &glyphs::STAR_FILLED, "Nothing saved", "Save a digest from its page to keep it here."),
        Filter::Hidden => blank(k, &glyphs::EYE_OFF, "Nothing hidden", ""),
        Filter::Topic(_) => blank(k, &LIBRARY, "No digests with this topic", ""),
    }
}
