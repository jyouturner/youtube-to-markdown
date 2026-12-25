use rune::{El, col, el, row, text};
use rune_kit::{ButtonVariant, Callout, DescriptionList, Field, Kit, Link, Select, Spinner, TextInput};

use crate::os::{COMPUTER, TRAY};
use super::*;

const EVERY: [(&str, i64); 5] = [("Every hour", 1), ("Every 3 hours", 3), ("Every 6 hours", 6), ("Every 12 hours", 12), ("Every day", 24)];

pub fn view(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let channels = strings_or_urls(&s.subs);
    let mut c = page("subscriptions").child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                el().grow(1.0).shrink().min_w(0.0).child(
                    TextInput::new(&s.channel)
                        .label("Channel or playlist")
                        .placeholder("Channel or playlist link, or @handle")
                        .on_edit(|s: &mut App| &mut s.channel)
                        .on_submit(|s: &mut App, _| s.add_channel())
                        .build(k)
                        .w_full()
                        .key("channel"),
                ),
            )
            .child(button(k, "subscribe", if s.adding_channel { "Adding…" } else { "Subscribe" }, ButtonVariant::Neutral, |s, _| s.add_channel())),
    );
    c = c.child(schedule(s, k, layer));
    let mut rows = col().w_full();
    if channels.is_empty() {
        rows = rows.child(note(k, "Subscribe to a channel and new videos are digested as they come out."));
    }
    for url in channels {
        let name = url.trim_start_matches("https://www.youtube.com/").trim_end_matches("/videos").to_owned();
        let (open, plan, drop) = (url.clone(), url.clone(), url.clone());
        rows = rows.child(
            row()
                .key(format!("sub-{url}"))
                .w_full()
                .gap(10.0)
                .py(8.0)
                .items_center()
                .child(initial(k, &name))
                .child(stretch(Link::new(name).truncate().on_press(move |_: &mut App, tx: &mut Tx| {
                    let _ = tx.open_url(&open);
                }).build(k)))
                .child(button(k, &format!("older-{url}"), "Older videos…", ButtonVariant::Neutral, move |s, _| s.plan_backfill(&plan)))
                .child(button(k, &format!("unsub-{url}"), "Unsubscribe", ButtonVariant::Ghost, move |s, _| s.remove_channel(&drop))),
        );
    }
    scrolling("subscriptions", c.child(rows))
}

/// A channel's first letter on its own colour.
fn initial(k: &Kit, name: &str) -> El {
    let letter = name.chars().find(|c| c.is_alphanumeric()).map_or("#".to_owned(), |c| c.to_uppercase().collect());
    el().size(32.0, 32.0).center().radius(16.0).fill(theme::pen_for(k, name).solid).child(text(letter).font(title_font(k, 15.0)).color(theme::on_solid()))
}

fn strings_or_urls(v: &rune_json::Value) -> Vec<String> {
    list(v, "subscriptions").iter().map(|c| c.as_str().unwrap_or_else(|| st(c, "url")).to_owned()).filter(|u| !u.is_empty()).collect()
}

/// A check that is already due starts within a minute, so it has no "ago".
fn next_check(at: Option<f64>) -> String {
    match at.filter(|t| *t > 0.0) {
        None => "Not scheduled".into(),
        Some(t) if t <= now() => "Due now".into(),
        Some(t) => relative(t),
    }
}

fn schedule(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(v) = s.subs.get("schedule") else { return el() };
    let hours = num(v, "poll_interval_hours") as i64;
    let names: Vec<String> = EVERY.iter().map(|e| e.0.to_owned()).collect();
    let now_label = EVERY.iter().find(|e| e.1 == hours).map_or_else(|| format!("Every {hours} hours"), |e| e.0.to_owned());
    let pick = choice(s, k, layer, "interval", "Check for new videos", &names, &now_label, |s, name| {
        if let Some(e) = EVERY.iter().find(|e| e.0 == name) {
            s.set_interval(e.1);
        }
    });
    let time = |key: &str| num_opt(v, key).filter(|t| *t > 0.0).map(relative);
    let last = match (time("last_started_at"), num_opt(v, "last_exit_code")) {
        (None, _) => "Never".to_owned(),
        (Some(t), Some(code)) if code != 0.0 => format!("{t}, failed"),
        (Some(t), _) => t,
    };
    let next = if s.polling { "Checking now".to_owned() } else { next_check(num_opt(v, "next_run_at")) };
    let mut c = col()
        .w_full()
        .gap(14.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_end()
                .child(el().w(330.0).child(pick))
                .child(spacer())
                .child(button(k, "check-now", if s.polling { "Checking…" } else { "Check now" }, ButtonVariant::Neutral, |s, _| s.check_now())),
        )
        .child(DescriptionList::new().item("Last check", last).item("Next check", next).label_width(120.0).build(k));
    if !flag(v, "is_scheduler") {
        c = c.child(note(k, format!("Another copy of yt2md on this {COMPUTER} is doing the scheduled checks.")));
    }
    c.child(note(
        k,
        format!("Each new video is digested without asking again, up to your budget block. Checks run while this app is open, including from the {TRAY}."),
    ))
}

/// A labelled menu of fixed choices.
#[allow(clippy::too_many_arguments)]
pub fn choice(
    s: &App,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    label: &str,
    options: &[String],
    current: &str,
    pick: impl Fn(&mut App, &str) + Clone + 'static,
) -> El {
    let trigger = Select::new(key, options)
        .label(label)
        .current(options.iter().map(String::as_str).find(|o| *o == current))
        .placeholder(current)
        .open(s.select == Some(key))
        .on_toggle(move |s: &mut App| s.select = if s.select == Some(key) { None } else { Some(key) })
        .on_close(|s: &mut App| s.select = None)
        .on_choose(move |s: &mut App, name: &str, _| {
            s.select = None;
            pick(s, name);
        })
        .build(k, layer);
    row().w_full().gap(12.0).items_center().child(stretch(text(label.to_owned()).font(k.ty.ui_medium).color(k.c.text_base))).child(trigger)
}

pub fn backfill(s: &App, k: &Kit) -> El {
    let b = &s.backfill;
    if let (None, Some(e)) = (&b.plan, &b.error) {
        return middle(k).child(col().w_full().max_w(460.0).child(Callout::danger().title("This list didn't load").description(e.clone()).build(k)));
    }
    let Some(p) = &b.plan else {
        return middle(k).child(Spinner::new().size(20.0).build(k)).child(note(k, "Listing the videos. Nothing starts yet."));
    };
    let counts = |key: &str| p.get("counts").map_or(0, |c| num(c, key) as i64);
    let n = s.backfill_size();
    let mut c = page("backfill")
        .child(text(b.url.clone()).font(k.ty.ui).color(k.c.text_muted).wrap().selectable(true))
        .child(
            DescriptionList::new()
                .item("Videos listed", counts("total").to_string())
                .item("Already digested", counts("digested").to_string())
                .item("Would be digested", n.to_string())
                .item("Estimated cost", format!("About {} ({} each)", usd(num(p, "est_usd")), usd(num(p, "per_video_usd"))))
                .label_width(150.0)
                .build(k),
        );
    if flag(p, "truncated") {
        c = c.child(note(k, "The list was cut at the most videos one backfill can take."));
    }
    if let Some(e) = &b.error {
        c = c.child(Callout::danger().title("The backfill didn't start").description(e.clone()).build(k));
    }
    let blocked = st(p, "blocked");
    if !blocked.is_empty() {
        c = c.child(Callout::warning().title("Your budget stops this").description(blocked).build(k));
    } else if n == 0 {
        c = c.child(note(k, "Everything here is already digested."));
    } else {
        let start = rune_kit::Button::new(format!("Digest {n} {}", if n == 1 { "video" } else { "videos" }))
            .variant(if b.starting { ButtonVariant::Loading } else { ButtonVariant::Contrast })
            .disabled(!s.backfill_confirmed() || b.starting)
            .on_press(|s: &mut App| s.start_backfill())
            .build(k)
            .key("backfill-start");
        c = c.child(
            row()
                .w_full()
                .gap(12.0)
                .items_end()
                .child(
                    el().w(260.0).child(
                        Field::new()
                            .label(format!("Type {n} to confirm the spending"))
                            .control(
                                TextInput::new(&b.count)
                                    .label("Number of videos to digest")
                                    .placeholder("Number of videos")
                                    .on_edit(|s: &mut App| &mut s.backfill.count)
                                    .on_submit(|s: &mut App, _| s.start_backfill())
                                    .build(k)
                                    .w_full()
                                    .key("backfill-count"),
                            )
                            .build(k)
                            .w_full(),
                    ),
                )
                .child(start),
        );
    }
    let rows = list(p, "entries").iter().map(|e| {
        let state = match st(e, "state") {
            "digested" => "Digested",
            "seen" => "Seen, not digested",
            _ => "New",
        };
        row().w_full().gap(12.0).py(6.0).items_center().child(stretch(text(st(e, "title").to_owned()).font(k.ty.ui).color(k.c.text_base).truncate())).child(small(k, state))
    });
    scrolling("backfill", c.child(col().w_full().children(rows)))
}
