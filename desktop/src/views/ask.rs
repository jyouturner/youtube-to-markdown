//! One question, answered from everything in the library.

use rune::{El, col, el, row, text};
use rune_kit::{ButtonVariant, Callout, Kit, Markdown, Spinner, TextInput};

use super::*;

pub fn view(s: &App, k: &Kit) -> El {
    let a = &s.ask;
    let question = TextInput::new(&a.query)
        .label("Ask your library")
        .placeholder("Ask about anything you've digested")
        .on_edit(|s: &mut App| &mut s.ask.query)
        .on_submit(|s: &mut App, _| s.ask_library())
        .build(k)
        .w_full()
        .key("ask-question");
    let mut bar = row()
        .w_full()
        .max_w(760.0)
        .px(28.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0).shrink().child(question))
        .child(button(k, "ask-go", "Ask", ButtonVariant::Contrast, |s, _| s.ask_library()));
    if !a.asked.is_empty() {
        bar = bar.child(button(k, "ask-clear", "Clear", ButtonVariant::Ghost, |s, _| s.clear_ask()));
    }
    let body = match &a.answer {
        _ if s.total == 0 => blank(k, &ASK, "Nothing to ask yet", "Add a video first. Then ask questions across everything you've digested."),
        None if a.asked.is_empty() => blank(
            k,
            &ASK,
            "Ask your library",
            "One answer written from all your digests, panels and transcripts, with a link to where each point comes from. A question costs a cent or two.",
        ),
        None => middle(k).child(Spinner::new().size(20.0).build(k)).child(note(k, "Reading your library")),
        Some(Err(why)) => middle(k).child(
            col().w_full().max_w(460.0).child(
                Callout::danger()
                    .title("Couldn't answer")
                    .description(why.clone())
                    .action(button(k, "ask-retry", "Try again", ButtonVariant::Neutral, |s, _| s.ask_library()))
                    .build(k),
            ),
        ),
        Some(Ok(answer)) if answer.status == "nothing" => {
            blank(k, &ASK, "Your library doesn't mention this", "No passage matched, so no AI was used and this was free. Try other words, or digest a video about it.")
        }
        Some(Ok(answer)) if answer.status == "blocked" => {
            middle(k).child(col().w_full().max_w(460.0).child(Callout::warning().title("This month's budget is used up").description(answer.markdown.clone()).build(k)))
        }
        Some(Ok(answer)) => answered(a.asked.as_str(), answer, k),
    };
    col().w_full().h_full().min_h(0.0).items_center().child(bar).child(body)
}

fn answered(asked: &str, answer: &Answer, k: &Kit) -> El {
    let mut body = page("ask").pt(12.0).gap(16.0).child(text(asked.to_owned()).font(title_font(k, 20.0)).color(k.c.text_base).wrap()).child(
        Markdown::new(answer.markdown.as_str()).key("ask-answer").selectable(true).on_link_tx(|s: &mut App, url, tx| s.follow(url, tx)).build(k),
    );
    if !answer.sources.is_empty() {
        let rows = answer.sources.iter().map(|p| {
            let n = p.n;
            row()
                .key(format!("source-{n}"))
                .role("button")
                .label(format!("Source {n}: {}", p.hit.title))
                .w_full()
                .px(10.0)
                .py(10.0)
                .gap(10.0)
                .radius(k.radius.md)
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut App| s.open_source(n))
                .child(text(format!("[{n}]")).font(k.ty.ui_medium).color(k.c.text_muted))
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(4.0)
                        .child(text(p.hit.title.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                        .child(text(p.hit.snippet.clone()).font(k.ty.ui).color(k.c.text_muted).wrap())
                        .child(small(k, p.hit.place())),
                )
        });
        body = body.child(line(k)).child(col().w_full().gap(0.0).child(heading(k, "Where this comes from")).children(rows));
    }
    let cost = if answer.usd >= 0.01 { format!("This answer cost {}.", usd(answer.usd)) } else { "This answer cost under $0.01.".to_owned() };
    scrolling("ask", body.child(small(k, cost)))
}
