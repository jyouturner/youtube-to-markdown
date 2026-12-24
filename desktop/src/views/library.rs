use rune::{Color, El, col, el, row, text};
use rune_kit::{ButtonVariant, Kit, Spinner, TextInput, glyphs};

use super::*;

pub fn view(s: &App, k: &Kit) -> El {
    let searching = !s.searched.is_empty();
    let list = if searching {
        hits(s, k)
    } else if !s.loaded {
        middle(k).child(Spinner::new().size(20.0).build(k))
    } else {
        let rows = s.visible();
        if rows.is_empty() { empty(s, k) } else { scrolling("library", page("library").gap(0.0).py(4.0).children(rows.into_iter().map(|d| digest_row(d, k)))) }
    };
    let search = TextInput::new(&s.search)
        .label("Search the library")
        .placeholder("Search titles, digests and transcripts")
        .on_edit(|s: &mut App| &mut s.search)
        .on_submit(|s: &mut App, _| s.run_search())
        .build(k)
        .w_full()
        .key("search");
    let mut bar = row().w_full().max_w(760.0).px(28.0).py(8.0).gap(8.0).items_center().child(el().grow(1.0).shrink().child(search));
    if searching {
        bar = bar.child(button(k, "clear-search", "Clear", ButtonVariant::Ghost, |s, _| s.clear_search()));
    }
    col().w_full().h_full().min_h(0.0).items_center().child(bar).child(list)
}

fn digest_row(d: &Digest, k: &Kit) -> El {
    let id = d.id.clone();
    let dot = el().size(7.0, 7.0).radius(4.0).fill(if d.read { Color::TRANSPARENT } else { k.c.bg_accent });
    let title = if d.title.is_empty() { &d.id } else { &d.title };
    let mut meta = d.byline();
    if !d.topics.is_empty() {
        meta = format!("{meta} · {}", d.topics.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
    }
    let mut r = row()
        .key(format!("digest-{}", d.id))
        .role("button")
        .label(format!("{title}{}", if d.read { "" } else { ", unread" }))
        .w_full()
        .px(10.0)
        .py(10.0)
        .gap(10.0)
        .items_center()
        .radius(k.radius.md)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut App| s.open_digest(&id, Tab::Digest, None))
        .child(dot)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(3.0)
                .child(text(title.clone()).font(if d.read { k.ty.ui } else { k.ty.ui_medium }).color(k.c.text_base).truncate())
                .child(small(k, meta).truncate()),
        );
    if d.saved {
        r = r.child(rune::icon(&glyphs::STAR_FILLED, 14.0).color(k.c.text_muted));
    }
    r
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
    let (title, body) = match &s.filter {
        Filter::All => ("Your library is empty", "Add a YouTube link, or drop a recording on this window."),
        Filter::Unread => ("Nothing unread", "New digests show up here until you open them."),
        Filter::Saved => ("Nothing saved", "Save a digest from its page to keep it here."),
        Filter::Hidden => ("Nothing hidden", ""),
        Filter::Topic(_) => ("No digests with this topic", ""),
    };
    let mut c = middle(k).child(heading(k, title));
    if !body.is_empty() {
        c = c.child(note(k, body));
    }
    if s.filter == Filter::All {
        c = c.child(button(k, "add-first", "Add a video", ButtonVariant::Contrast, |s, _| s.open_add(Vec::new())));
    }
    c
}
