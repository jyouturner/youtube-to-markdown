use rune::{Color, Drag, El, FileDialogOptions, Phase, PlayerState, SurfaceFit, col, el, row, text};
use rune_kit::{ButtonVariant, Callout, Checkbox, Dialog, IconButton, IconButtonVariant, Kit, Link, Markdown, SegmentedControl, SegmentedMetrics, Spinner, TextInput, glyphs};

use crate::os::{COMPUTER, SHOW_FOLDER, SYSTEM};
use super::*;

const VIDEO_H: f32 = 270.0;

/// The buttons at the right of the title bar.
pub fn actions(s: &App, k: &Kit) -> El {
    let Some(r) = &s.reader else { return el() };
    let d = &r.digest;
    let toggle = |key: &'static str, label: &'static str, on: bool, flag: &'static str| {
        let id = r.id.clone();
        button(k, key, label, ButtonVariant::Ghost, move |s, _| s.set_flag(&id, flag, !on))
    };
    let mut bar = row().gap(2.0).items_center();
    if !d.local {
        let url = d.url.clone();
        bar = bar.child(button(k, "open-source", "Open on YouTube", ButtonVariant::Ghost, move |_, tx| {
            let _ = tx.open_url(&url);
        }));
    }
    bar.child(toggle("mark-read", if d.read { "Mark unread" } else { "Mark read" }, d.read, "read"))
        .child(toggle("save", if d.saved { "Unsave" } else { "Save" }, d.saved, "saved"))
        .child(toggle("hide", if d.dismissed { "Unhide" } else { "Hide" }, d.dismissed, "dismissed"))
        .child(button(k, "delete", "Delete", ButtonVariant::Ghost, |s, _| s.deleting = true))
}

pub fn view(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(r) = &s.reader else { return middle(k) };
    delete_dialog(s, r, k, layer);
    download_dialog(r, k, layer);
    if r.loading {
        return middle(k).child(Spinner::new().size(20.0).build(k));
    }
    if let Some(e) = &r.error {
        return middle(k).child(col().w_full().max_w(460.0).child(Callout::danger().title("This digest didn't open").description(e.clone()).build(k)));
    }
    let names: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).collect();
    let at = Tab::ALL.iter().position(|t| *t == r.tab);
    let tabs = SegmentedControl::new(&names, at).label("Part of the digest").as_tabs().on_pick(|s: &mut App, i, _| s.show_tab(Tab::ALL[i]));
    // A plus marks what the digest doesn't have yet and can be made.
    let tabs = Tab::ALL.iter().enumerate().fold(tabs, |t, (i, tab)| match tab {
        Tab::Transcript => t,
        _ if r.has(*tab) => t,
        _ => t.icon(i, &glyphs::PLUS).description(i, "Not made yet"),
    });
    // As wide as the narrowest window allows, shared out by name so that all six read whole.
    let mut snug = k.clone();
    snug.segments_fit_labels = true;
    snug.metrics.segmented = Some(SegmentedMetrics { padding_x: 8.0, ..SegmentedMetrics::kit(k) });
    let tabs = tabs.width(Some(448.0)).icon_size(10.0).build(&snug);
    let byline = row().w_full().gap(12.0).items_center().child(stretch(small(k, r.digest.byline()).truncate()));
    let byline = byline.child(button(k, "download", "Download…", ButtonVariant::Neutral, |s, _| s.open_download()));
    let head = col()
        .key("head")
        .w_full()
        .max_w(760.0)
        .px(28.0)
        .gap(10.0)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text(r.digest.title.clone()).key("title").font(title_font(k, 26.0)).color(k.c.text_base).wrap().selectable(true))
                .child(byline),
        )
        .child(tabs.key("tabs"));
    let mut root = col().w_full().h_full().min_h(0.0).items_center().gap(12.0);
    if r.player.is_some() {
        root = root.child(player(s, r, k));
    }
    // On its own page the voice's controls are in its card.
    if let Some((part, _)) = r.sound.as_ref().filter(|_| r.tab != Tab::Audio) {
        let bar = row().key("voice-bar").w_full().max_w(760.0).px(28.0).gap(10.0).items_center();
        root = root.child(
            bar.child(small(k, format!("{} audio", part.label()))).child(stretch(voice(r, k))).child(
                IconButton::new(&glyphs::CLOSE).variant(IconButtonVariant::GhostMuted).label("Stop the audio").on_press(|s: &mut App| {
                    if let Some(r) = &mut s.reader {
                        r.sound = None;
                    }
                }).build(k),
            ),
        );
    }
    root.child(head).child(match r.tab {
        Tab::Transcript => transcript(r, k),
        Tab::Slides => slides(s, r, k),
        Tab::Audio => audio(s, r, k),
        tab => document(s, r, tab, k),
    })
}

fn document(s: &App, r: &Reader, tab: Tab, k: &Kit) -> El {
    let mut body = page(tab.key());
    match r.documents.get(tab.key()) {
        Some(md) => {
            let (images, sizes, blank) = (r.images.clone(), r.picture_sizes.clone(), r.blank.clone());
            let empty = blank.as_ref().map(|b| b.id());
            let (room, fill) = (sizes.clone(), k.c.surface_hover);
            body = body.child(
                Markdown::new(md.as_str())
                    .key(format!("md-{}-{}", r.id, tab.key()))
                    .selectable(true)
                    .images(move |src| {
                        let image = images.get(src)?;
                        let waiting = !image.is_ready() && sizes.contains_key(src);
                        if waiting { blank.clone() } else { Some(image.clone()) }
                    })
                    // A picture still being decoded gets an empty box of its own size.
                    .image_frame(move |e, frame| match room.get(frame.src) {
                        Some([w, h]) if Some(frame.image.id()) == empty => {
                            el().role("image").label(frame.alt.to_owned()).w_full().max_w(*w).aspect_ratio(w / h).radius(4.0).fill(fill)
                        }
                        _ => e,
                    })
                    .on_link_tx(|s: &mut App, url, tx| s.follow(url, tx))
                    .build(k),
            );
        }
        None => body = body.child(make(s, r, tab.key(), &format!("There is no {} yet.", tab.label().to_lowercase()), k)),
    }
    if tab == Tab::Digest {
        body = body.child(line(k)).child(tags(r, k));
    }
    scrolling(&format!("{}-{}", r.id, tab.key()), body)
}

/// A missing part, and the button that makes it.
fn make(s: &App, r: &Reader, kind: &str, why: &str, k: &Kit) -> El {
    row().w_full().gap(12.0).items_center().child(stretch(note(k, why))).child(maker(s, r, kind, "Generate", ButtonVariant::Neutral, k))
}

/// The button that makes a part, with what it costs, or how far that is.
fn maker(s: &App, r: &Reader, kind: &str, label: &str, look: ButtonVariant, k: &Kit) -> El {
    if s.running_for(&r.id, kind) {
        return row().gap(8.0).items_center().child(Spinner::new().size(14.0).build(k)).child(note(k, "Working"));
    }
    let label = match r.estimates.get(kind) {
        Some(cost) if *cost >= 0.01 => format!("{label} · about {}", usd(*cost)),
        Some(cost) if *cost > 0.0 => format!("{label} · under $0.01"),
        _ => label.to_owned(),
    };
    let kind = kind.to_owned();
    button(k, &format!("make-{kind}"), label, look, move |s, _| s.generate(&kind))
}

fn tags(r: &Reader, k: &Kit) -> El {
    let mut c = row().w_full().gap(6.0).items_center().flex_wrap();
    for t in &r.digest.topics {
        let (open, drop) = (t.clone(), t.clone());
        c = c.child(
            row()
                .gap(2.0)
                .items_center()
                .pl(8.0)
                .radius(12.0)
                .fill(theme::pen_for(k, t).wash)
                .child(Link::new(t.clone()).on_press(move |s: &mut App, _: &mut Tx| s.show_filter(Filter::Topic(open.clone()))).build(k))
                .child(
                    IconButton::new(&glyphs::CLOSE)
                        .variant(IconButtonVariant::GhostMuted)
                        .control_size(rune_kit::ControlSize::Mini)
                        .label(format!("Remove topic {t}"))
                        .on_press(move |s: &mut App| s.change_tags(None, Some(drop.clone())))
                        .build(k),
                ),
        );
    }
    let input = TextInput::new(&r.tag)
        .label("Add a topic")
        .placeholder("Add a topic")
        .on_edit_opt(|s: &mut App| s.reader.as_mut().map(|r| &mut r.tag))
        .on_submit(|s: &mut App, _| {
            let t = s.reader.as_ref().map_or(String::new(), |r| r.tag.text.trim().to_owned());
            if !t.is_empty() {
                s.change_tags(Some(t), None);
            }
        })
        .build(k);
    c.child(el().w(150.0).child(input.w_full().key("tag-input")))
}

/// Slides aren't made with the digest, so their page says what they are and what they cost.
fn slides(s: &App, r: &Reader, k: &Kit) -> El {
    let (title, why, act) = match r.slides.clone() {
        Some(path) => {
            let folder = path.clone();
            let open = button(k, "open-slides", "Open slides", ButtonVariant::Contrast, move |s, tx| {
                if tx.open_path(&path).is_err() {
                    s.fail(format!("{SYSTEM} couldn't open the slides. Is there an app for .pptx files?"));
                }
            });
            let show = button(k, "show-slides", SHOW_FOLDER, ButtonVariant::Neutral, move |_, tx| {
                let _ = tx.reveal_path(&folder);
            });
            let why = "A PowerPoint file with the slides shown in the video, each with what was said over it in the notes.";
            ("The slides are ready", why, row().gap(8.0).child(open).child(show))
        }
        None => {
            let title = if s.running_for(&r.id, "slides") { "Making the slides" } else { "No slides yet" };
            let why = "yt2md can pick out the slides shown in the video and put them in a PowerPoint file, each with what was said over it in the notes. Best for talks and lectures.";
            (title, why, maker(s, r, "slides", "Make slides", ButtonVariant::Contrast, k))
        }
    };
    let words = col().w_full().gap(4.0).child(text(title).font(k.ty.ui_medium).color(k.c.text_base)).child(note(k, why));
    let card = row().key("slides-card").w_full().gap(16.0).items_start().px(20.0).py(20.0).radius(k.radius.lg).fill(k.c.layer_01);
    let card = card.child(theme::tile(k, theme::SKY, &SLIDES, 44.0)).child(col().grow(1.0).shrink().min_w(0.0).gap(14.0).items_start().child(words).child(act));
    scrolling(&format!("{}-slides", r.id), page("slides").child(card))
}

/// Every text's spoken version: a player for the ones that exist, a button for the others.
fn audio(s: &App, r: &Reader, k: &Kit) -> El {
    let paid = s.settings.get("values").is_some_and(|v| st(v, "tts_provider") == "elevenlabs");
    let why = if paid {
        "Listen instead of reading. Making a version uses your ElevenLabs credits.".to_owned()
    } else {
        format!("Listen instead of reading. Versions are made with a voice from this {COMPUTER}, for free.")
    };
    let mut body = page("audio").gap(16.0).child(note(k, why));
    for part in Tab::SPOKEN {
        let name = part.key();
        let title = text(part.label()).font(k.ty.ui_medium).color(k.c.text_base);
        let mut card = col().key(format!("audio-{name}")).w_full().gap(10.0).px(16.0).py(14.0).radius(k.radius.lg).fill(k.c.layer_01);
        let made = r.audio.iter().find(|(n, _)| n == name).map(|(_, p)| p.clone());
        card = card.child(match made {
            Some(path) => {
                let head = row().w_full().gap(8.0).items_center().child(stretch(title));
                let head = head.child(button(k, &format!("show-audio-{name}"), SHOW_FOLDER, ButtonVariant::Ghost, move |_, tx| {
                    let _ = tx.reveal_path(&path);
                }));
                if r.sound.as_ref().is_some_and(|(t, _)| *t == part) {
                    col().w_full().gap(10.0).child(head).child(voice(r, k))
                } else {
                    head.child(button(k, &format!("play-audio-{name}"), "Play", ButtonVariant::Contrast, move |s, tx| s.play_sound(part, tx)))
                }
            }
            None if !r.documents.contains_key(name) => {
                let first = format!("There is no {name} to read out yet.");
                row().w_full().gap(12.0).items_center().child(stretch(col().gap(2.0).child(title).child(small(k, first))))
            }
            None => row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child(stretch(title))
                .child(maker(s, r, &format!("audio_{name}"), "Make audio", ButtonVariant::Neutral, k)),
        });
        body = body.child(card);
    }
    scrolling(&format!("{}-audio", r.id), body)
}

/// The controls of the spoken version being played, or why it can't be.
fn voice(r: &Reader, k: &Kit) -> El {
    let Some(p) = r.voice() else { return el() };
    if let PlayerState::Failed(why) = p.state() {
        return note(k, format!("This file doesn't play: {why}"));
    }
    controls(p, Reader::voice, "voice", k)
}

fn transcript(r: &Reader, k: &Kit) -> El {
    let Some(blocks) = &r.transcript else { return middle(k).child(Spinner::new().size(20.0).build(k)) };
    if blocks.is_empty() {
        return middle(k).child(note(k, "There is no transcript for this video."));
    }
    let here = r.player.as_ref().map(|p| p.time());
    let current = here.and_then(|t| blocks.iter().rposition(|b| b.start <= t));
    scrolling(
        &format!("{}-transcript", r.id),
        page("transcript").gap(4.0).children(blocks.iter().enumerate().map(|(i, b)| {
            let at = b.start;
            row()
                .key(format!("block-{i}"))
                .w_full()
                .gap(14.0)
                .px(8.0)
                .py(8.0)
                .items_start()
                .radius(k.radius.md)
                .fill(if current == Some(i) { k.c.layer_01 } else { Color::TRANSPARENT })
                .child(el().w(58.0).child(Link::new(clock(at)).on_press(move |s: &mut App, tx: &mut Tx| s.seek(at, tx)).build(k).key(format!("at-{i}"))))
                .child(col().grow(1.0).shrink().min_w(0.0).child(text(b.text.clone()).font(k.ty.body).color(k.c.text_base).wrap().selectable(true)))
        })),
    )
}

fn player(s: &App, r: &Reader, k: &Kit) -> El {
    let Some(p) = &r.player else { return el() };
    let state = p.state();
    if let PlayerState::Failed(why) = &state {
        let making = s.running_for(&r.id, "playback");
        let mut c = if making {
            Callout::info().title("Making a copy that plays here").description("It appears here when it's ready.")
        } else if r.converted {
            Callout::warning().title("This recording doesn't play here").description(why.to_string())
        } else {
            Callout::warning()
                .title(format!("{SYSTEM} can't play this kind of file"))
                .description("yt2md can make a copy that plays here. It's free, and the original stays as it is.")
                .action(button(k, "make-playback", "Make a playable copy", ButtonVariant::Neutral, |s, _| s.generate("playback")))
        };
        if let Some(path) = r.media.clone().filter(|_| !making) {
            c = c.action(button(k, "open-media", "Open in another app", ButtonVariant::Ghost, move |_, tx| {
                let _ = tx.open_path(&path);
            }));
        }
        return col().key("player-note").w_full().max_w(760.0).px(28.0).child(c.build(k));
    }
    let playing = p.is_playing();
    let mut c = col().key("player").w_full().max_w(760.0).px(28.0).gap(6.0);
    if !p.is_audio() {
        let (w, h) = p.natural_size().unwrap_or((16, 9));
        let width = (VIDEO_H * w as f32 / h as f32).min(704.0);
        c = c.child(
            row().w_full().justify_center().child(
                el().key("video")
                    .role("button")
                    .label(if playing { "Pause video" } else { "Play video" })
                    .w(width)
                    .h(VIDEO_H)
                    .radius(k.radius.md)
                    .video(p, SurfaceFit::Fit)
                    .on_press(|s: &mut App, tx: &mut Tx| s.toggle_play(Reader::video, tx)),
            ),
        );
    }
    c.child(controls(p, Reader::video, "video", k))
}

/// Play or pause, the position, and the time.
fn controls(p: &rune::Player, which: Which, key: &str, k: &Kit) -> El {
    let dur = p.duration().filter(|d| *d > 0.0).unwrap_or(0.0);
    let playing = p.is_playing();
    let press = el()
        .key(format!("play-{key}"))
        .role("button")
        .label(if playing { "Pause" } else { "Play" })
        .size(38.0, 38.0)
        .center()
        .radius(19.0)
        .fill(k.c.bg_contrast)
        .hover_fill(k.c.contrast_hover)
        .hover_scale(1.06)
        .press_scale(0.94)
        .on_press(move |s: &mut App, tx: &mut Tx| s.toggle_play(which, tx))
        .child(rune::icon(if playing { &PAUSE } else { &PLAY }, 17.0).color(k.c.icon_contrast));
    row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(press)
        .child(scrub(p.time(), dur, which, key, k))
        .child(text(format!("{} / {}", clock(p.time()), clock(dur))).key(format!("clock-{key}")).font(k.ty.small).color(k.c.text_muted))
}

fn scrub(time: f64, dur: f64, which: Which, key: &str, k: &Kit) -> El {
    let done = if dur > 0.0 { (time / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let go = move |s: &mut App, at: f64, rough: bool, tx: &mut Tx| {
        if let Some(p) = s.reader.as_ref().and_then(which) {
            if rough { p.seek_fast(at) } else { p.seek(at) }
            tx.wake_after(std::time::Duration::from_millis(16));
        }
    };
    row()
        .key(format!("scrub-{key}"))
        .role("slider")
        .label("Playback position")
        .range_value(time, 0.0, dur.max(1e-6))
        .a11y_value(format!("{} of {}", clock(time), clock(dur)))
        .range_step(5.0)
        .on_step(move |s: &mut App, steps, tx| go(s, (time + steps as f64 * 5.0).clamp(0.0, dur), false, tx))
        .grow(1.0)
        .h(20.0)
        .items_center()
        .on_drag(move |s: &mut App, d: &mut Drag, tx| {
            if dur > 0.0 && d.w > 0.0 {
                let at = f64::from((d.x / d.w).clamp(0.0, 1.0)) * dur;
                go(s, at, d.phase == Phase::Move, tx);
            }
        })
        .child(
            row()
                .w_full()
                .h(6.0)
                .radius(3.0)
                .fill(k.c.layer_03)
                .child(el().h(6.0).w_frac(done).radius(3.0).fill(k.c.bg_accent)),
        )
}

fn delete_dialog(s: &App, r: &Reader, k: &Kit, layer: &mut Vec<El>) {
    Dialog::alert("delete-dialog", "Delete this digest?")
        .open(s.deleting)
        .width(420.0)
        .fit()
        .description(format!(
            "“{}” and everything made from it, including the saved video and transcript, will be removed. This can't be undone.",
            r.digest.title
        ))
        .footer(
            row()
                .gap(8.0)
                .child(button(k, "keep", "Keep it", ButtonVariant::Neutral, |s, _| s.deleting = false))
                .child(button(k, "delete-now", "Delete", ButtonVariant::Danger, |s, _| s.delete_open())),
        )
        .on_close(|s: &mut App| s.deleting = false)
        .build(k, layer);
}

/// Which texts go into the Markdown file, and where it goes.
fn download_dialog(r: &Reader, k: &Kit, layer: &mut Vec<El>) {
    let none = Vec::new();
    let chosen = r.download.as_ref().unwrap_or(&none);
    let mut list = col().w_full().gap(12.0);
    for part in Tab::TEXTS {
        let words = r.words.get(part.key());
        let size = words.map_or("Not made yet".to_owned(), |n| format!("{} words", thousands(*n)));
        let tick = Checkbox::new(chosen.contains(&part)).label(part.label()).aria_disabled(words.is_none());
        let tick = if words.is_some() { tick.on_toggle(move |s: &mut App| s.tick_download(part)) } else { tick };
        list = list.child(row().key(format!("part-{}", part.key())).w_full().items_center().child(stretch(tick.build(k).w_full())).child(small(k, size)));
    }
    let total: u64 = chosen.iter().filter_map(|t| r.words.get(t.key())).sum();
    let ready = !chosen.is_empty();
    let name = r.file_name.clone();
    let act = |label: &str, look: ButtonVariant| Button::new(label).variant(look).disabled(!ready);
    let copy = act("Copy", ButtonVariant::Neutral).on_press(|s: &mut App, _: &mut Tx| s.copy_download()).build(k).key("download-copy");
    let save = act("Save file…", ButtonVariant::Contrast)
        .on_press(move |_: &mut App, tx: &mut Tx| {
            let mut options = FileDialogOptions::new().filter("Markdown", &["md"]);
            options.file_name = Some(name.clone());
            tx.save_file(options, |s: &mut App, answer, _| match answer {
                Ok(Some(path)) => s.save_download(path),
                Ok(None) => {}
                Err(e) => s.fail(format!("The save window didn't open: {e}")),
            });
        })
        .build(k)
        .key("download-save");
    Dialog::new("download-dialog", "Download as Markdown")
        .open(r.download.is_some())
        .width(420.0)
        .fit()
        .description("One text file with the parts you choose, ready for ChatGPT, Claude, NotebookLM or your notes.")
        .child(col().w_full().px(16.0).pt(4.0).pb(16.0).child(list))
        .footer(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(stretch(small(k, if ready { format!("{} words in all", thousands(total)) } else { "Choose at least one part".into() })))
                .child(copy)
                .child(save),
        )
        .on_close(|s: &mut App| s.close_download())
        .build(k, layer);
}
