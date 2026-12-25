use rune::{El, FileDialogOptions, col, row, text};
use rune_kit::{ButtonVariant, Callout, Dialog, Field, Kit, Spinner, TextInput};

use super::*;

pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let a = &s.add;
    let ready = a.picks.iter().filter(|p| p.can_start()).count();
    let total: f64 = a.picks.iter().filter(|p| p.can_start()).map(Pick::cost).sum();
    let link = Field::new()
        .label("YouTube link")
        .control(
            TextInput::new(&a.link)
                .label("YouTube link")
                .placeholder("https://www.youtube.com/watch?v=…")
                .on_edit(|s: &mut App| &mut s.add.link)
                .on_submit(|s: &mut App, _| s.start_link())
                .build(k)
                .w_full()
                .key("add-link"),
        )
        .build(k)
        .w_full();
    let price = match (num(&s.usual, "est_usd"), num(&s.usual, "ask_above_usd")) {
        (usual, ask) if usual > 0.0 && usual < ask => format!("A video usually costs about {}. From {} on, yt2md asks first.", usd(usual), usd(ask)),
        (usual, _) if usual > 0.0 => format!("A video usually costs about {}, so yt2md asks before starting.", usd(usual)),
        _ => String::new(),
    };
    let mut body = col().w_full().gap(14.0).child(col().w_full().gap(6.0).child(link).child(small(k, price).wrap()));
    body = body.child(
        row().w_full().gap(8.0).items_center().child(stretch(note(k, "Or choose recordings, or drop them on the window."))).child(button(
            k,
            "choose-files",
            "Choose files…",
            ButtonVariant::Neutral,
            |s, tx| {
                let options = FileDialogOptions::new().confirm_label("Choose");
                let asked = tx.open_files(options, |s: &mut App, chosen, _| match chosen {
                    Ok(Some(files)) => s.add_files(&files),
                    Ok(None) => {}
                    Err(e) => s.fail(format!("The file chooser didn't open: {e}")),
                });
                let _ = (s, asked);
            },
        )),
    );
    if a.picks.iter().any(|p| !p.path.is_empty()) {
        body = body.child(
            switch(k, "add-slides", "Also make slides from recordings", "Adds a PowerPoint file. The cost below includes it.", a.slides, |s| {
                s.add.slides = !s.add.slides;
                for p in s.add.picks.iter_mut().filter(|p| !p.path.is_empty()) {
                    p.plan = None;
                }
                s.add.run += 1; // answers priced the old way no longer count
                s.price_picks();
            }),
        );
    }
    for (i, p) in a.picks.iter().enumerate() {
        body = body.child(line(k)).child(pick(i, p, k));
    }
    // A typed link goes first; Return in its box does the same.
    let typed = !a.link.text.trim().is_empty();
    let label = match ready {
        _ if typed => "Start digest".to_owned(),
        0 => "Start digest".to_owned(),
        1 => format!("Start digest · about {}", usd(total)),
        n => format!("Start {n} digests · about {}", usd(total)),
    };
    let start = rune_kit::Button::new(label)
        .variant(if a.busy { ButtonVariant::Loading } else { ButtonVariant::Contrast })
        .disabled((ready == 0 && !typed) || a.busy)
        .on_press(move |s: &mut App| if typed { s.start_link() } else { s.start_picks() })
        .build(k)
        .key("add-start");
    Dialog::new("add-dialog", "Add to your library")
        .open(a.open)
        .width(560.0)
        .fit()
        .child(col().w_full().px(16.0).pt(4.0).pb(16.0).child(body))
        .footer(row().gap(8.0).child(button(k, "add-cancel", "Cancel", ButtonVariant::Ghost, |s, _| s.add.open = false)).child(start))
        .on_close(|s: &mut App| s.add.open = false)
        .build(k, layer);
}

fn pick(i: usize, p: &Pick, k: &Kit) -> El {
    let name = match &p.plan {
        Some(Ok(v)) if !st(v, "title").is_empty() => st(v, "title").to_owned(),
        _ if !p.title.is_empty() => p.title.clone(),
        _ if p.path.is_empty() => p.url.clone(),
        _ => crate::os::file_name(&p.path).to_owned(),
    };
    let mut c = col().key(format!("pick-{i}")).w_full().gap(6.0).child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(stretch(text(name).font(k.ty.ui_medium).color(k.c.text_base).truncate()))
            .child(button(k, &format!("pick-remove-{i}"), "Remove", ButtonVariant::Ghost, move |s, _| {
                if i < s.add.picks.len() && !s.add.busy {
                    s.add.picks.remove(i);
                }
            })),
    );
    match &p.plan {
        None => c = c.child(row().gap(8.0).items_center().child(Spinner::new().size(14.0).build(k)).child(note(k, "Working out the cost"))),
        Some(Err(e)) => c = c.child(Callout::danger().title("Can't add this").description(e.clone()).build(k)),
        Some(Ok(v)) => {
            let blocked = st(v, "blocked");
            let llm = v.get("llm");
            if flag(v, "exists") {
                let id = st(v, "video_id").to_owned();
                c = c.child(row().w_full().gap(8.0).items_center().child(stretch(note(k, "Already in your library."))).child(button(
                    k,
                    &format!("pick-open-{i}"),
                    "Open it",
                    ButtonVariant::Neutral,
                    move |s, _| {
                        s.add.open = false;
                        s.open_digest(&id, Tab::Digest, None);
                    },
                )));
            } else if flag(v, "running") {
                c = c.child(note(k, "Already being digested."));
            } else if !blocked.is_empty() {
                c = c.child(Callout::warning().title("Your budget stops this").description(blocked).build(k));
            } else if llm.is_some_and(|l| !flag(l, "ready")) {
                c = c.child(
                    Callout::warning()
                        .title("No AI provider is set up")
                        .description(llm.map_or("", |l| st(l, "reason")))
                        .action(button(k, "pick-setup", "Open setup", ButtonVariant::Neutral, |s, _| {
                            s.add.open = false;
                            s.go(Route::Setup);
                        }))
                        .build(k),
                );
            } else {
                let length = num_opt(v, "duration_secs").filter(|d| *d > 0.0).map_or("Length unknown".into(), clock);
                c = c.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(stretch(note(k, format!("{length} · based on {}", st(v, "basis")))))
                        .child(text(format!("About {}", usd(num(v, "est_usd")))).font(k.ty.ui_medium).color(k.c.text_base)),
                );
                if flag(v, "long") {
                    c = c.child(Callout::warning().title("This is a long video").description("It can cost more than the usual price shown here.").build(k));
                }
            }
        }
    }
    if let Some(Err(e)) = &p.started {
        c = c.child(Callout::danger().title("This didn't start").description(e.clone()).build(k));
    }
    c
}
