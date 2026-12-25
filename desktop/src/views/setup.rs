use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Callout, Kit, Spinner, glyphs};

use super::*;

pub fn view(s: &App, k: &Kit) -> El {
    let v = &s.setup;
    if v.is_null() {
        return middle(k).child(Spinner::new().size(20.0).build(k));
    }
    let ready = v.get("llm").is_some_and(|l| flag(l, "ready"));
    let mut c = page("setup");
    c = c.child(if ready {
        Callout::success()
            .title("Ready to digest videos")
            .description(v.get("llm").map_or(String::new(), |l| format!("Using {}.", st(l, "label"))))
            .build(k)
    } else {
        Callout::warning()
            .title("yt2md needs an AI provider to write digests")
            .description("Add an API key from Anthropic, OpenAI or Google Gemini. One is enough. The provider bills you for each digest.")
            .build(k)
    });
    c = c.child(col().w_full().gap(14.0).child(heading(k, "API keys")).child(settings::key_fields(s, k)));
    let tools = list(v, "tools").iter().map(|t| {
        let path = st(t, "path");
        let found = !path.is_empty();
        row()
            .w_full()
            .gap(10.0)
            .py(7.0)
            .items_center()
            .child(rune::icon(if found { &glyphs::CIRCLE_CHECK } else { &glyphs::WARNING }, 15.0).color(if found { k.c.success.fg } else { k.c.warning.fg }))
            .child(rune::el().w(80.0).child(text(st(t, "name").to_owned()).font(k.ty.ui_medium).color(k.c.text_base)))
            .child(stretch(small(k, if found { path.to_owned() } else { format!("Not found. Needed for {}.", st(t, "needed_for")) }).truncate()))
    });
    c = c.child(col().w_full().gap(4.0).child(heading(k, "Tools")).children(tools));
    if ready {
        c = c.child(row().child(button(k, "setup-done", "Go to the library", ButtonVariant::Contrast, |s, _| s.go(Route::Library))));
    }
    scrolling("setup", c)
}
