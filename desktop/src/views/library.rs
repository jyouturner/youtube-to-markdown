use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{ButtonVariant, Kit, Spinner, TextInput, glyphs};

use super::*;

const WIDEST: f32 = 1080.0;
const GAP: f32 = 18.0;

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
    col().w_full().h_full().min_h(0.0).items_center().child(bar).child(list)
}

fn cards(s: &App, mut rows: Vec<&Digest>, k: &Kit, room: f32) -> El {
    let mut c = page("library").max_w(WIDEST).pt(8.0).pb(28.0).gap(GAP);
    // The newest unread digest leads the whole library.
    if s.filter == Filter::All
        && let Some(i) = rows.iter().position(|d| !d.read)
    {
        c = c.child(up_next(s, rows.remove(i), k));
    }
    let columns = if room.min(WIDEST) >= 800.0 { 3 } else { 2 };
    for (n, some) in rows.chunks(columns).enumerate() {
        let mut line = row().key(format!("row-{n}")).w_full().gap(GAP).children(some.iter().map(|d| card(s, d, k)));
        for _ in some.len()..columns {
            line = line.child(el().w(0.0).grow(1.0));
        }
        c = c.child(line);
    }
    c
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
fn cover(s: &App, d: &Digest, k: &Kit) -> El {
    let p = pen_of(d, k);
    let face = match s.covers.get(&d.id).filter(|(_, i)| i.is_ready()) {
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
    let mut c = el().w_full().aspect_ratio(16.0 / 9.0).clip_rounded(k.radius.md).child(face);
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
        Filter::All => blank(k, &PLAY, "Your library is empty", "Add a YouTube link, or drop a recording on this window.")
            .child(button(k, "add-first", "Add a video", ButtonVariant::Contrast, |s, _| s.open_add(Vec::new()))),
        Filter::Unread => blank(k, &glyphs::CHECK, "Nothing unread", "New digests show up here until you open them."),
        Filter::Saved => blank(k, &glyphs::STAR_FILLED, "Nothing saved", "Save a digest from its page to keep it here."),
        Filter::Hidden => blank(k, &glyphs::EYE_OFF, "Nothing hidden", ""),
        Filter::Topic(_) => blank(k, &LIBRARY, "No digests with this topic", ""),
    }
}
