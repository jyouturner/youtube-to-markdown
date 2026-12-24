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
            .description(v.get("llm").map_or(String::new(), |l| format!("Using {}.", backend_name(st(l, "backend")).replacen("The", "the", 1))))
            .build(k)
    } else {
        Callout::warning()
            .title("yt2md needs Claude to write digests")
            .description("Use an Anthropic API key, which is billed per digest, or your Claude subscription through Claude Code.")
            .build(k)
    });
    c = c.child(col().w_full().gap(10.0).child(heading(k, "Anthropic API key")).child(settings::key_field(s, k)));
    c = c.child(claude(v, k));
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

pub fn backend_name(id: &str) -> &str {
    match id {
        "auto" => "Whichever is ready",
        "api" => "The Anthropic API",
        "claude-code" => "Claude Code",
        "claude-code-pty" => "Claude Code, on your subscription",
        other => other,
    }
}

fn claude(v: &rune_json::Value, k: &Kit) -> El {
    let Some(c) = v.get("claude") else { return rune::el() };
    let (installing, signing) = (flag(c, "install_running"), flag(c, "login_running"));
    let mut head = row().w_full().gap(10.0).items_center();
    let status = if installing {
        "Installing"
    } else if signing {
        "Finish signing in, in your browser"
    } else if !flag(c, "installed") {
        "Not installed for yt2md"
    } else if flag(c, "logged_in") {
        "Installed and signed in"
    } else {
        "Installed, not signed in"
    };
    head = head.child(stretch(note(k, status)));
    if installing || signing {
        head = head.child(Spinner::new().size(14.0).build(k));
    } else if !flag(c, "installed") {
        head = head.child(button(k, "claude-install", "Install", ButtonVariant::Neutral, |s, _| s.claude("install")));
    } else if flag(c, "logged_in") {
        head = head.child(button(k, "claude-logout", "Sign out", ButtonVariant::Ghost, |s, _| s.claude("logout")));
    } else {
        head = head.child(button(k, "claude-login", "Sign in", ButtonVariant::Neutral, |s, _| s.claude("login")));
    }
    let mut out = col().w_full().gap(10.0).child(heading(k, "Claude Code")).child(head);
    for key in ["install_error", "login_error"] {
        let why = st(c, key);
        if !why.is_empty() {
            out = out.child(Callout::danger().title(if key == "install_error" { "Installing failed" } else { "Signing in failed" }).description(why).build(k));
        }
    }
    out
}
