use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Kit, Spinner};

use super::*;

pub fn view(s: &App, k: &Kit) -> El {
    if s.jobs.is_empty() {
        return middle(k).child(heading(k, "No jobs yet")).child(note(k, "Digests, slides and audio you start show their progress here."));
    }
    scrolling("jobs", page("jobs").gap(0.0).children(s.jobs.iter().map(|j| job_row(s, j, k))))
}

fn job_row(s: &App, j: &Job, k: &Kit) -> El {
    let id = j.id;
    let video = j.video_id.clone();
    let took = |from: f64, to: f64| clock((to - from).max(0.0));
    let state = if j.running() {
        let stage = if j.stage.is_empty() { "Running" } else { &j.stage };
        format!("{} · {stage} · {}", j.what(), took(j.started_at, now()))
    } else if j.error == "Cancelled" {
        format!("{} · Stopped {}", j.what(), relative(j.ended_at))
    } else if j.failed() {
        format!("{} · Failed {}", j.what(), relative(j.ended_at))
    } else {
        format!("{} · Finished {} in {}", j.what(), relative(j.ended_at), took(j.started_at, j.ended_at))
    };
    let mut head = row().w_full().gap(10.0).items_center();
    if j.running() {
        head = head.child(Spinner::new().size(14.0).build(k));
    }
    head = head.child(
        col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(3.0)
            .child(text(j.name().to_owned()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
            .child(small(k, state).truncate()),
    );
    if j.running() && j.can_cancel {
        head = head.child(button(k, &format!("cancel-{id}"), "Stop", ButtonVariant::Neutral, move |s, _| s.job_action(id, "cancel")));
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
