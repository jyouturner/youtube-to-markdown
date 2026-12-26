use rune::{El, col, el, row, text};
use rune_kit::{ButtonVariant, Kit, Spinner, glyphs};

use super::*;

pub fn view(s: &App, k: &Kit) -> El {
    if s.jobs.is_empty() {
        return blank(k, &glyphs::CLOCK, "No jobs yet", "Digests, slides and audio you start show their progress here.");
    }
    scrolling("jobs", page("jobs").gap(0.0).children(s.jobs.iter().map(|j| job_row(s, j, k))))
}

fn job_row(s: &App, j: &Job, k: &Kit) -> El {
    let id = j.id;
    let video = j.video_id.clone();
    let took = |from: f64, to: f64| clock((to - from).max(0.0));
    let state = if j.running() {
        format!("{} · {} · {}", j.what(), j.now_doing(), took(j.started_at, now()))
    } else if j.error == "Cancelled" {
        format!("{} · Stopped {}", j.what(), relative(j.ended_at))
    } else if j.failed() {
        format!("{} · Failed {}", j.what(), relative(j.ended_at))
    } else {
        format!("{} · Finished {} in {}", j.what(), relative(j.ended_at), took(j.started_at, j.ended_at))
    };
    let mut head = row().w_full().gap(10.0).items_center();
    head = head.child(if j.running() {
        el().size(32.0, 32.0).center().radius(10.0).fill(theme::pen(k, theme::SKY).wash).child(Spinner::new().size(16.0).build(k))
    } else if j.error == "Cancelled" {
        theme::tile(k, theme::YELLOW, &PAUSE, 32.0)
    } else if j.failed() {
        theme::tile(k, theme::PINK, &glyphs::WARNING, 32.0)
    } else {
        theme::tile(k, theme::MINT, &glyphs::CHECK, 32.0)
    });
    let mut words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(3.0)
        .child(text(j.name().to_owned()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .child(small(k, state).truncate());
    if j.running() && j.steps > 0 {
        words = words.child(el().w_full().pt(5.0).child(steps(j, k)));
    }
    head = head.child(words);
    if j.running() && j.can_cancel {
        head = head.child(button(k, &format!("cancel-{id}"), "Stop", ButtonVariant::Neutral, move |s, _| s.job_action(id, "cancel")));
    } else if j.kind == "idea" && !j.running() {
        // Trying again costs money, so it is done from the page that shows the price.
        head = head.child(button(k, &format!("open-{id}"), "Open", ButtonVariant::Neutral, |s, _| s.go(Route::Ideas)));
    } else if j.failed() && j.kind != "backfill" {
        head = head.child(button(k, &format!("retry-{id}"), "Try again", ButtonVariant::Neutral, move |s, _| s.job_action(id, "retry")));
    } else if !j.running() && !video.is_empty() && s.digests.iter().any(|d| d.id == video) {
        head = head.child(button(k, &format!("open-{id}"), "Open", ButtonVariant::Neutral, move |s, _| s.open_digest(&video, Tab::Digest, None)));
    }
    let log = s.job_log.as_ref().filter(|(open, _)| *open == id);
    head = head.child(button(k, &format!("log-{id}"), if log.is_some() { "Hide log" } else { "Log" }, ButtonVariant::Ghost, move |s, _| s.show_log(id)));
    let mut c = col().key(format!("job-{id}")).w_full().py(12.0).gap(8.0).child(head);
    if j.failed() && !j.error.is_empty() && j.error != "Cancelled" {
        c = c
            .child(text(j.error.clone()).font(k.ty.ui).color(k.c.danger.fg).wrap().selectable(true))
            .child(row().child(button(k, &format!("copy-{id}"), "Copy error details", ButtonVariant::Neutral, move |s, _| s.copy_report(id))));
    }
    if let Some((_, log)) = log {
        let shown = if log.is_empty() { "This job has written nothing yet." } else { log };
        c = c.child(
            col().w_full().padding(12.0).radius(k.radius.md).fill(k.c.layer_01).child(text(shown.to_owned()).font(k.ty.mono).color(k.c.text_muted).wrap().selectable(true)),
        );
    }
    c.child(line(k))
}
