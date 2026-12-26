//! One question from the notebook, researched on the web: one idea back or, often, none.
//! Prices, limits and which question is next all come from the engine.

use rune::{El, col, el, icon, row, text};
use rune_json::Value;
use rune_kit::{ButtonVariant, Callout, DescriptionList, IconButton, IconButtonVariant, Kit, Link, Spinner, TextInput, glyphs};

use super::*;

const SHOWN_AT_FIRST: usize = 6;
static NONE: Value = Value::Null;

fn part<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&NONE)
}

fn id_of(v: &Value) -> i64 {
    num(v, "id") as i64
}

pub fn view(s: &App, k: &Kit) -> El {
    let i = &s.ideas;
    let p = &i.page;
    if p.is_null() {
        return match &i.error {
            Some(why) => middle(k).child(
                col().w_full().max_w(460.0).child(
                    Callout::danger()
                        .title("Ideas couldn't be loaded")
                        .description(why.clone())
                        .action(button(k, "ideas-reload", "Try again", ButtonVariant::Neutral, |s, _| s.load_ideas()))
                        .build(k),
                ),
            ),
            None => middle(k).child(Spinner::new().size(20.0).build(k)).child(note(k, "Opening your notebook")),
        };
    }
    let empty = st(p, "why") == "empty";
    let mut c = page("ideas").child(top(s, k));
    if let Some(q) = num_opt(p, "ask_pause").and_then(|id| list(p, "questions").iter().find(|q| id_of(q) == id as i64)) {
        let id = id_of(q);
        c = c.child(
            Callout::info()
                .title("Pause this question?")
                .description(format!("Twice in a row you said an idea was good but not your topic. The question was: {}", st(q, "text")))
                .action(button(k, "pause-asked", "Pause it", ButtonVariant::Neutral, move |s, _| s.change_question(id, "status", "paused".into())))
                .build(k),
        );
    }
    if let Some(idea) = i.idea() {
        if i.shown.is_some() {
            c = c.child(row().w_full().child(Link::new("Back to the newest").leading_icon(&glyphs::CHEVRON_LEFT).on_press(|s: &mut App, _: &mut Tx| s.show_latest_idea()).build(k)));
        }
        match st(idea, "status") {
            "ready" => c = c.child(line(k)).child(the_idea(s, idea, k)),
            // The newest result that wasn't an idea is already at the top of the page.
            _ if i.shown.is_some() => c = c.child(no_idea(idea, k, None)),
            _ => {}
        }
    }
    c = bets(c, p, k);
    c = earlier(c, s, k);
    if !empty || !list(p, "questions").is_empty() {
        c = c.child(line(k)).child(notebook(s, k, empty));
    }
    c = c.child(line(k)).child(fields(s, k)).child(small(k, st(p, "leaves")).wrap());
    scrolling("ideas", c)
}

fn card(k: &Kit) -> El {
    col().w_full().padding(18.0).gap(12.0).radius(k.radius.lg).fill(k.c.layer_01)
}

fn para(k: &Kit, s: impl Into<String>) -> El {
    text(s.into()).font(k.ty.body).color(k.c.text_base).wrap().selectable(true)
}

fn buttons() -> El {
    row().w_full().gap(8.0).items_center().flex_wrap()
}

// ---- the top of the page ----

fn top(s: &App, k: &Kit) -> El {
    let i = &s.ideas;
    let p = &i.page;
    if let Some(r) = p.get("running").filter(|r| !r.is_null()) {
        return running(r, k);
    }
    let mut c = col().w_full().gap(14.0);
    let ready = flag(p, "ready");
    let last = p.get("current").filter(|v| !v.is_null() && i.shown.is_none());
    let last_status = last.map_or("", |l| st(l, "status"));
    if let Some(last) = last.filter(|_| last_status != "ready") {
        let again = (ready && i.active().iter().any(|q| num(q, "id") == num(last, "question_id"))).then(|| st(p, "price_line"));
        c = c.child(no_idea(last, k, again));
    }
    match st(p, "why") {
        "no_key" => c.child(
            Callout::info()
                .title("Ideas needs an Anthropic key")
                .description("Ideas searches and reads the web with Anthropic's tools, so it needs an Anthropic key even when another company writes your digests.")
                .action(button(k, "ideas-settings", "Open Settings", ButtonVariant::Neutral, |s, _| s.go(Route::Settings)))
                .build(k),
        ),
        "blocked" => c.child(Callout::warning().title("A spending limit stops new ideas for now").description(st(p, "reason")).build(k)),
        "empty" => c.child(start_here(s, k)),
        _ => c.child(next_up(s, k, last)),
    }
}

fn start_here(s: &App, k: &Kit) -> El {
    if s.ideas.editing == Some(0) {
        return card(k).child(heading(k, "Your first question")).child(question_form(s, k));
    }
    col()
        .w_full()
        .items_center()
        .gap(12.0)
        .py(28.0)
        .child(theme::pile(k, &BULB))
        .child(text("Start with a question you keep coming back to").font(title_font(k, 20.0)).color(k.c.text_base).wrap())
        .child(col().w_full().max_w(520.0).child(note(
            k,
            "Ideas takes one question from your notebook, reads what people have written about it lately, and comes back with one idea worth saying out loud. Often it comes back with nothing, and says so.",
        )))
        .child(button(k, "question-first", "Add a question", ButtonVariant::Contrast, |s, _| s.edit_question(0)))
}

fn next_up(s: &App, k: &Kit, last: Option<&Value>) -> El {
    let i = &s.ideas;
    let p = &i.page;
    let chooses = i.chooses();
    let q = i.next_question();
    if q.is_none() && !chooses {
        return el();
    }
    let label = match last {
        _ if i.starting => "Starting…",
        _ => "Find an idea",
    };
    let title = q.map_or("Ideas will choose the question", |q| st(q, "text"));
    let why = q.map_or(st(p, "choose_line"), |q| st(q, "why"));
    let mut c = card(k).child(small(k, "Next question")).child(text(title.to_owned()).font(title_font(k, 18.0)).color(k.c.text_base).wrap());
    if !why.is_empty() {
        c = c.child(note(k, why));
    }
    let mut press = buttons().child(button(k, "idea-find", label, ButtonVariant::Contrast, |s, _| s.find_idea()));
    if i.active().len() > 1 {
        let other = if chooses { "Pick one myself" } else { "Another question" };
        press = press.child(button(k, "idea-other", other, ButtonVariant::Ghost, |s, _| s.another_question()));
    }
    let month = format!("{} {} of {} used this month.", st(p, "price_line"), usd(num(p, "month_spent_usd")), usd(num(p, "month_cap_usd")));
    c.child(press).child(small(k, month).wrap())
}

fn running(r: &Value, k: &Kit) -> El {
    let job = Job { step: num(r, "step") as usize, steps: num(r, "steps") as usize, ..Job::default() };
    card(k)
        .child(row().gap(8.0).items_center().child(Spinner::new().size(14.0).build(k)).child(small(k, "Looking for an idea")))
        .child(text(st(r, "question").to_owned()).font(title_font(k, 18.0)).color(k.c.text_base).wrap())
        .child(steps(&job, k))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child(stretch(note(k, format!("Step {} of {}: {}", job.step, job.steps, st(r, "doing")))))
                .child(small(k, format!("{} so far", usd(num(r, "spent_usd")))))
                .child(button(k, "idea-stop", "Stop", ButtonVariant::Neutral, |s, _| s.stop_idea())),
        )
        .child(small(k, "It takes a few minutes. You can leave this page; a note tells you when it ends.").wrap())
}

/// A run that ended without an idea: nothing good enough, or something broke. `again` is the
/// price line, when the same question can be tried again from here.
fn no_idea(idea: &Value, k: &Kit, again: Option<&str>) -> El {
    let cost = format!("It cost {}.", usd(num(idea, "cost_usd")));
    let question = st(idea, "question");
    if st(idea, "status") == "nothing" {
        let mut c = card(k).child(text("Nothing good enough this time").font(title_font(k, 18.0)).color(k.c.text_base));
        if !question.is_empty() {
            c = c.child(small(k, question).wrap());
        }
        let closest = st(part(idea, "body"), "closest");
        if !closest.is_empty() {
            c = c.child(labelled(k, "The closest it got", closest));
        }
        if !st(idea, "reason").is_empty() {
            c = c.child(labelled(k, "Why it fell short", st(idea, "reason")));
        }
        for n in strings(part(idea, "body"), "notes") {
            c = c.child(small(k, n).wrap());
        }
        return c.child(small(k, cost));
    }
    let question_id = num(idea, "question_id") as i64;
    let mut words = format!("{} {cost}", st(idea, "reason"));
    if !question.is_empty() {
        words = format!("{words} The question was: {question}");
    }
    let mut note = Callout::danger().title(if st(idea, "status") == "blocked" { "The last run was stopped by a limit" } else { "The last run didn't finish" });
    if let Some(price) = again {
        words = format!("{words} Trying again: {}", lower_first(price));
        note = note.action(button(k, "idea-again", "Try again", ButtonVariant::Neutral, move |s, _| {
            s.ideas.pick = Some(question_id);
            s.find_idea();
        }));
    }
    note.description(words).build(k)
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

fn labelled(k: &Kit, label: &str, words: &str) -> El {
    col().w_full().gap(3.0).child(text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_muted)).child(para(k, words))
}

// ---- one idea ----

fn cited(row: &Value, key: &str) -> String {
    list(row, key).iter().filter_map(Value::as_f64).map(|n| format!("[{}]", n as i64)).collect()
}

fn section(k: &Kit, title: &str, body: El) -> El {
    col().w_full().gap(8.0).child(heading(k, title)).child(body)
}

fn points(k: &Kit, rows: &[Value]) -> El {
    col().w_full().gap(8.0).children(rows.iter().map(|r| {
        row()
            .w_full()
            .gap(8.0)
            .child(text("•").font(k.ty.body).color(k.c.text_muted))
            .child(col().grow(1.0).shrink().min_w(0.0).child(para(k, format!("{} {}", st(r, "text"), cited(r, "sources")).trim().to_owned())))
    }))
}

fn the_idea(s: &App, idea: &Value, k: &Kit) -> El {
    let b = part(idea, "body");
    let mut c = col().key(format!("idea-{}", id_of(idea))).w_full().gap(22.0);
    let mut head = col().w_full().gap(8.0);
    if !st(idea, "question").is_empty() {
        head = head.child(small(k, st(idea, "question")).wrap());
    }
    if flag(b, "imported") {
        // Written down before Ideas existed: only the claim is known.
        head = head.child(text(st(idea, "claim").to_owned()).font(title_font(k, 22.0)).color(k.c.text_base).wrap().selectable(true));
        return c.child(head).child(answer(s, idea, k));
    }
    head = head.child(text(st(b, "title").to_owned()).font(title_font(k, 26.0)).color(k.c.text_base).wrap().selectable(true));
    c = c.child(head);
    let sky = theme::pen(k, theme::SKY);
    c = c.child(
        col()
            .w_full()
            .padding(18.0)
            .gap(8.0)
            .radius(k.radius.lg)
            .fill(sky.wash)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(text("Say it like this").font(k.ty.small_medium).color(sky.ink))
                    .child(spacer())
                    .child(button(k, "idea-copy", "Copy", ButtonVariant::Neutral, |s, _| s.copy_idea_line())),
            )
            .child(text(st(b, "say_it").to_owned()).font(title_font(k, 18.0)).color(k.c.text_base).wrap().selectable(true)),
    );
    if !st(b, "claim").is_empty() {
        c = c.child(para(k, st(b, "claim")));
    }
    let link = part(b, "link");
    if !link.is_null() {
        c = c.child(section(k, "Borrowed from another field", borrowed(link, k)));
    }
    c = c.child(section(k, "What's changing", points(k, list(b, "changing")))).child(section(k, "Evidence", points(k, list(b, "evidence"))));
    let t = part(b, "tested");
    if !t.is_null() {
        let mut body = col().w_full().gap(10.0).child(para(k, st(t, "did"))).child(labelled(k, "What it shows", st(t, "shows"))).child(labelled(k, "What it doesn't show", st(t, "does_not_show")));
        if !st(t, "made_up").is_empty() {
            body = body.child(col().w_full().gap(4.0).child(row().child(theme::pill(k, theme::pen(k, theme::PINK), "Made-up numbers"))).child(note(k, st(t, "made_up"))));
        }
        c = c.child(section(k, "What I tested", body));
    }
    c = c
        .child(section(
            k,
            "The best argument against it",
            col().w_full().gap(10.0).child(para(k, format!("{} {}", st(b, "against"), cited(b, "against_sources")).trim().to_owned())).child(disputes(b, "against", k)).child(labelled(k, "The reply", st(b, "reply"))),
        ))
        .child(section(k, "What isn't proven", col().w_full().gap(10.0).child(para(k, st(b, "unproven"))).child(disputes(b, "unproven", k))))
        .child(section(
            k,
            "The bet",
            col().w_full().gap(4.0).child(para(k, st(b, "bet"))).child(small(k, format!("{}% sure, to be settled by {}", num(b, "bet_confidence") as i64, day(st(b, "bet_ends"))))),
        ))
        .child(section(k, "Has it been said already?", para(k, st(b, "said_already"))));
    for n in strings(b, "notes") {
        c = c.child(small(k, n).wrap());
    }
    let checker = part(b, "checker_note");
    if !checker.is_null() {
        c = c.child(checker_note(checker, k));
    }
    let cut = list(b, "cut");
    if !cut.is_empty() {
        let n = cut.len();
        c = c.child(
            small(k, format!("{n} sentence{} cut after the last check, for saying more than the sources. Nothing was written in {}. The cut text is under \"Cut after the check\" below.", if n == 1 { " was" } else { "s were" }, if n == 1 { "its place" } else { "their place" }))
                .wrap(),
        );
    }
    c = c.child(line(k)).child(answer(s, idea, k));
    let sources = list(idea, "sources");
    let lost = list(idea, "lost");
    let read = sources.iter().filter(|x| st(x, "used_for") != "skipped").count();
    c = c.child(fold(s, k, "sources", format!("Sources ({read})"), || col().w_full().gap(12.0).children(sources.iter().map(|x| source(x, k)))));
    if !cut.is_empty() {
        c = c.child(fold(s, k, "cut", format!("Cut after the check ({})", cut.len()), || {
            col().w_full().gap(12.0).children(cut.iter().map(|x| col().w_full().gap(3.0).child(para(k, st(x, "sentence"))).child(note(k, st(x, "why")))))
        }));
    }
    if !lost.is_empty() {
        c = c.child(fold(s, k, "lost", format!("Ideas that lost ({})", lost.len()), || {
            col().w_full().gap(12.0).children(lost.iter().map(|l| col().w_full().gap(3.0).child(para(k, st(l, "claim"))).child(note(k, st(l, "why_lost")))))
        }));
    }
    c.child(fold(s, k, "cost", format!("Cost ({})", usd(num(idea, "cost_usd"))), || {
        let mut d = DescriptionList::new().label_width(150.0);
        for row in list(idea, "spend") {
            let calls = num(row, "calls") as i64;
            let unsure = if num(row, "unknown") > 0.0 { ", counted at the most it could be" } else { "" };
            d = d.item(capital(st(row, "stage")), format!("{} for {calls} call{}{unsure}", usd(num(row, "usd")), if calls == 1 { "" } else { "s" }));
        }
        d.build(k)
    }))
}

/// The link to another field the idea was built on. When no page that was read
/// supports it, it is the engine's own guess and says so.
fn borrowed(link: &Value, k: &Kit) -> El {
    let mut c = col().w_full().gap(10.0).child(labelled(k, &format!("In {}", st(link, "field")), st(link, "there"))).child(labelled(k, "What that suggests here", st(link, "here")));
    if flag(link, "guess") {
        c = c.child(col().w_full().gap(4.0).child(row().child(theme::pill(k, theme::pen(k, theme::LILAC), "The engine's own guess"))).child(note(k, "No page that was read supports this link. Treat it as a way of seeing the idea, not as evidence.")));
    } else {
        c = c.child(small(k, format!("Supported by {}", cited(link, "sources"))));
    }
    c
}

/// What the final check thought of the idea as a matter of taste. It never
/// stops an idea: the reader decides.
/// Caveats the last check disputed. They stay in the text above; this says
/// which sentence and what the check thought was wrong with it.
fn disputes(b: &Value, field: &str, k: &Kit) -> El {
    let mut c = col().w_full().gap(8.0);
    if !list(b, "disputed").iter().any(|d| st(d, "field") == field) {
        return el();
    }
    for d in list(b, "disputed").iter().filter(|d| st(d, "field") == field) {
        c = c.child(
            card(k)
                .gap(4.0)
                .child(text("The check disputed a sentence here").font(k.ty.small_medium).color(k.c.text_muted))
                .child(para(k, format!("\u{201c}{}\u{201d}", st(d, "sentence"))))
                .child(labelled(k, "What it disputed", st(d, "why")))
                .child(small(k, "The sentence was kept, because it is one of the idea's own caveats.").wrap()),
        );
    }
    c
}

fn checker_note(n: &Value, k: &Kit) -> El {
    let what = match (flag(n, "familiar"), flag(n, "not_worth_saying")) {
        (true, true) => "The check thought this may be familiar already, and may not be worth bringing up.",
        (true, false) => "The check thought this may be familiar already.",
        _ => "The check thought this may not be worth bringing up.",
    };
    let mut c = card(k).gap(6.0).child(text("A note from the check").font(k.ty.small_medium).color(k.c.text_muted)).child(para(k, what));
    if !st(n, "why").is_empty() {
        c = c.child(labelled(k, "Its reason", st(n, "why")));
    }
    c.child(small(k, "This is an opinion, not a fault in the evidence. You decide what is worth saying.").wrap())
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn source(x: &Value, k: &Kit) -> El {
    let host = st(x, "host");
    if st(x, "used_for") == "skipped" {
        return small(k, format!("Skipped {host}: {}", st(x, "skipped_why"))).wrap();
    }
    let url = st(x, "url").to_owned();
    let title = if st(x, "title").is_empty() { host } else { st(x, "title") };
    let mut facts = vec![host.to_owned(), if st(x, "published").is_empty() { "date not confirmed".to_owned() } else { day(st(x, "published")) }];
    if !st(x, "author").is_empty() {
        facts.push(st(x, "author").to_owned());
    }
    if !flag(x, "first_hand") {
        facts.push("not first-hand".to_owned());
    }
    let mut words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(3.0)
        .child(row().w_full().child(Link::new(title.to_owned()).wrap().on_press(move |_: &mut App, tx: &mut Tx| {
            let _ = tx.open_url(&url);
        }).build(k)))
        .child(small(k, facts.join(" · ")).wrap());
    if !st(x, "interest").is_empty() {
        words = words.child(small(k, format!("What the author sells: {}", st(x, "interest"))).wrap());
    }
    row().key(format!("source-{}", num(x, "n") as i64)).w_full().gap(10.0).child(text(format!("[{}]", num(x, "n") as i64)).font(k.ty.ui_medium).color(k.c.text_muted)).child(words)
}

/// A part that stays shut until its heading is pressed.
fn fold(s: &App, k: &Kit, name: &'static str, title: String, body: impl FnOnce() -> El) -> El {
    let open = s.ideas.open.contains(name);
    let head = row()
        .key(format!("fold-{name}"))
        .role("button")
        .label(title.clone())
        .w_full()
        .gap(6.0)
        .py(6.0)
        .items_center()
        .radius(k.radius.md)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut App| s.toggle_idea_part(name))
        .child(icon(if open { &glyphs::CHEVRON_DOWN } else { &glyphs::CHEVRON_RIGHT }, 14.0).color(k.c.text_muted))
        .child(heading(k, title));
    let c = col().w_full().gap(10.0).child(head);
    if open { c.child(el().w_full().pl(20.0).child(body())) } else { c }
}

fn said(key: &str, label: &str) -> String {
    match key {
        "bring_up" => "You said you'd bring it up.".into(),
        "not_mine" => "You said it's good, but not your topic.".into(),
        "obvious" => "You said it's too obvious.".into(),
        "unconvinced" => "You said you're not convinced.".into(),
        _ => format!("Your answer: {label}."),
    }
}

fn answer(s: &App, idea: &Value, k: &Kit) -> El {
    let i = &s.ideas;
    let given = st(idea, "answer");
    if given.is_empty() || i.changing {
        let mut press = buttons();
        for a in list(&i.page, "answers") {
            let key = st(a, "key").to_owned();
            let look = if key == "bring_up" { ButtonVariant::Contrast } else { ButtonVariant::Neutral };
            press = press.child(button(k, &format!("answer-{key}"), st(a, "label"), look, move |s, _| s.answer_idea(key.clone())));
        }
        if i.changing {
            press = press.child(button(k, "answer-keep", "Cancel", ButtonVariant::Ghost, |s, _| s.ideas.changing = false));
        }
        let why = TextInput::new(&i.note).label("A line on why").placeholder("A line on why (optional)").on_edit(|s: &mut App| &mut s.ideas.note).build(k).w_full().key("idea-note");
        return col().w_full().gap(10.0).child(heading(k, "What do you make of it?")).child(why).child(press);
    }
    let mut c = col().w_full().gap(10.0).child(
        row()
            .w_full()
            .gap(10.0)
            .items_center()
            .child(text(said(given, st(idea, "answer_label"))).font(k.ty.ui_medium).color(k.c.text_base))
            .child(Link::new("Change").on_press(|s: &mut App, _: &mut Tx| s.ideas.changing = true).build(k)),
    );
    if !st(idea, "answer_note").is_empty() {
        c = c.child(note(k, st(idea, "answer_note")));
    }
    if given != "bring_up" {
        return c;
    }
    match num_opt(idea, "brought_up_at") {
        Some(at) => {
            c = c.child(note(k, format!("You brought it up {}.", ago(at))));
            if !st(idea, "reaction").is_empty() {
                c = c.child(labelled(k, "How it went", st(idea, "reaction")));
            }
            c
        }
        None => c.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    el().grow(1.0).shrink().min_w(0.0).child(
                        TextInput::new(&i.reaction)
                            .label("How it went")
                            .placeholder("How did people react? (optional)")
                            .on_edit(|s: &mut App| &mut s.ideas.reaction)
                            .on_submit(|s: &mut App, _| s.idea_brought_up())
                            .build(k)
                            .w_full()
                            .key("idea-reaction"),
                    ),
                )
                .child(button(k, "idea-brought", "I brought it up", ButtonVariant::Neutral, |s, _| s.idea_brought_up())),
        ),
    }
}

// ---- below the idea ----

fn bets(mut c: El, p: &Value, k: &Kit) -> El {
    let all = list(p, "bets");
    if all.is_empty() {
        return c;
    }
    let mut rows = col().w_full().gap(14.0);
    for b in all {
        let id = num(b, "idea_id") as i64;
        let result = st(b, "result");
        let mut one = col().key(format!("bet-{id}")).w_full().gap(6.0).child(para(k, st(b, "text")));
        let when = if st(b, "ends_on").is_empty() { "no date".to_owned() } else { day(st(b, "ends_on")) };
        let sure = num_opt(b, "confidence").map_or(String::new(), |n| format!("{}% sure · ", n as i64));
        if flag(b, "due") {
            let press = |key: &str, label: &str, result: &'static str| button(k, &format!("bet-{id}-{key}"), label, ButtonVariant::Neutral, move |s: &mut App, _: &mut Tx| s.settle_bet(id, result));
            one = one
                .child(small(k, format!("{sure}Due {when}. How did it turn out?")))
                .child(buttons().child(press("right", "Right", "right")).child(press("wrong", "Wrong", "wrong")).child(press("unclear", "Can't tell", "unclear")));
        } else if result == "open" {
            one = one.child(small(k, format!("{sure}Open until {when}")));
        } else {
            let (pen, word) = match result {
                "right" => (theme::MINT, "Right"),
                "wrong" => (theme::PINK, "Wrong"),
                _ => (theme::LILAC, "Can't tell"),
            };
            one = one.child(row().gap(8.0).items_center().child(theme::pill(k, theme::pen(k, pen), word)).child(small(k, format!("{sure}Was due {when}"))));
        }
        rows = rows.child(one);
    }
    c = c.child(line(k));
    c.child(section(k, "Bets", rows))
}

fn earlier(c: El, s: &App, k: &Kit) -> El {
    let i = &s.ideas;
    let on_page = i.idea().map(id_of);
    let all: Vec<&Value> = list(&i.page, "ideas").iter().filter(|x| st(x, "status") != "running").collect();
    // One run, already on the page, is not a list.
    if all.is_empty() || (all.len() == 1 && on_page == Some(id_of(all[0]))) {
        return c;
    }
    let shown = if i.open.contains("earlier") { all.len() } else { SHOWN_AT_FIRST };
    let mut rows = col().w_full();
    for x in all.iter().take(shown) {
        let id = id_of(x);
        let title = [st(x, "title"), st(x, "claim"), st(x, "question")].into_iter().find(|t| !t.is_empty()).unwrap_or("A run without a question");
        let (pen, word) = match (st(x, "status"), st(x, "answer_label")) {
            ("ready", "") => (theme::SKY, "Not answered yet"),
            ("ready", label) => (theme::MINT, label),
            ("nothing", _) => (theme::LILAC, "Nothing good enough"),
            _ => (theme::PINK, "Didn't finish"),
        };
        let mut when = format!("{} · {}", ago(num(x, "started_at")), usd(num(x, "cost_usd")));
        if num_opt(x, "brought_up_at").is_some() {
            when.push_str(" · brought up");
        }
        rows = rows.child(
            row()
                .key(format!("earlier-{id}"))
                .role("button")
                .label(title.to_owned())
                .w_full()
                .px(10.0)
                .py(10.0)
                .gap(10.0)
                .items_center()
                .radius(k.radius.md)
                .hover_fill(k.c.hover)
                .fill(if on_page == Some(id) { k.c.layer_01 } else { rune::Color::TRANSPARENT })
                .on_press(move |s: &mut App| s.show_idea(id))
                .child(col().grow(1.0).shrink().min_w(0.0).gap(3.0).child(text(title.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).truncate()).child(small(k, when)))
                .child(theme::pill(k, theme::pen(k, pen), word)),
        );
    }
    if all.len() > shown {
        rows = rows.child(row().w_full().px(10.0).py(6.0).child(Link::new(format!("Show all {}", all.len())).on_press(|s: &mut App, _: &mut Tx| s.toggle_idea_part("earlier")).build(k)));
    }
    c.child(line(k)).child(section(k, "Earlier runs", rows))
}

fn question_form(s: &App, k: &Kit) -> El {
    let i = &s.ideas;
    col()
        .w_full()
        .gap(8.0)
        .child(
            TextInput::new(&i.question)
                .label("The question")
                .placeholder("A question you keep coming back to")
                .on_edit(|s: &mut App| &mut s.ideas.question)
                .on_submit(|s: &mut App, _| s.save_question())
                .build(k)
                .w_full()
                .key("question-text"),
        )
        .child(
            TextInput::new(&i.why)
                .label("Why it matters to you")
                .placeholder("Why it matters to you (optional)")
                .on_edit(|s: &mut App| &mut s.ideas.why)
                .on_submit(|s: &mut App, _| s.save_question())
                .build(k)
                .w_full()
                .key("question-why"),
        )
        .child(
            buttons()
                .child(button(k, "question-save", "Save", ButtonVariant::Contrast, |s, _| s.save_question()))
                .child(button(k, "question-cancel", "Cancel", ButtonVariant::Ghost, |s, _| s.ideas.editing = None)),
        )
}

fn notebook(s: &App, k: &Kit, empty: bool) -> El {
    let i = &s.ideas;
    let next = i.next_question().map(id_of);
    let running = i.page.get("running").is_some_and(|r| !r.is_null());
    let mut head = row().w_full().items_center().child(heading(k, "Notebook")).child(spacer());
    if i.editing.is_none() {
        head = head.child(button(k, "question-add", "Add a question", ButtonVariant::Neutral, |s, _| s.edit_question(0)));
    }
    let mut c = col().w_full().gap(14.0).child(head);
    if i.editing == Some(0) && !empty {
        c = c.child(card(k).child(question_form(s, k)));
    }
    for q in list(&i.page, "questions").iter().filter(|q| st(q, "status") != "removed") {
        let id = id_of(q);
        if i.editing == Some(id) {
            c = c.child(card(k).child(question_form(s, k)));
            continue;
        }
        let paused = st(q, "status") == "paused";
        let mut marks = row().gap(6.0).items_center();
        if next == Some(id) && !running {
            marks = marks.child(theme::pill(k, theme::pen(k, theme::SKY), "Next"));
        }
        if flag(q, "guess") {
            marks = marks.child(theme::tag(k, "My guess"));
        }
        if paused {
            marks = marks.child(theme::pill(k, theme::pen(k, theme::LILAC), "Paused"));
        }
        let ink = if paused { k.c.text_muted } else { k.c.text_base };
        let mut one = col().key(format!("question-{id}")).w_full().gap(6.0).child(
            row().w_full().gap(10.0).child(col().grow(1.0).shrink().min_w(0.0).child(text(st(q, "text").to_owned()).font(k.ty.ui_medium).color(ink).wrap())).child(marks),
        );
        if !st(q, "why").is_empty() {
            one = one.child(small(k, st(q, "why")).wrap());
        }
        let mut press = buttons();
        let small_button = |key: &str, label: &str, f: Box<dyn Fn(&mut App)>| button(k, &format!("question-{id}-{key}"), label, ButtonVariant::Ghost, move |s: &mut App, _: &mut Tx| f(s));
        if flag(q, "guess") {
            press = press.child(small_button("keep", "Keep", Box::new(move |s| s.change_question(id, "guess", false.into()))));
        }
        press = press.child(small_button("edit", "Edit", Box::new(move |s| s.edit_question(id))));
        if paused {
            press = press.child(small_button("resume", "Resume", Box::new(move |s| s.change_question(id, "status", "active".into()))));
        } else {
            if next != Some(id) {
                press = press.child(small_button("next", "Use next", Box::new(move |s| s.ideas.pick = Some(id))));
            }
            press = press.child(small_button("pause", "Pause", Box::new(move |s| s.change_question(id, "status", "paused".into()))));
        }
        press = press.child(small_button("remove", "Remove", Box::new(move |s| s.change_question(id, "status", "removed".into()))));
        c = c.child(one.child(press));
    }
    c
}

fn fields(s: &App, k: &Kit) -> El {
    let i = &s.ideas;
    let mut chips = row().w_full().gap(6.0).items_center().flex_wrap();
    for f in strings(&i.page, "fields") {
        let drop = f.clone();
        chips = chips.child(
            row()
                .key(format!("field-{f}"))
                .gap(2.0)
                .items_center()
                .pl(10.0)
                .radius(12.0)
                .fill(k.c.layer_01)
                .child(text(f.clone()).font(k.ty.ui).color(k.c.text_base))
                .child(
                    IconButton::new(&glyphs::CLOSE)
                        .variant(IconButtonVariant::GhostMuted)
                        .control_size(rune_kit::ControlSize::Mini)
                        .label(format!("Remove the field {f}"))
                        .on_press(move |s: &mut App| s.change_idea_fields("remove", drop.clone()))
                        .build(k),
                ),
        );
    }
    let add = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            el().grow(1.0).shrink().min_w(0.0).child(
                TextInput::new(&i.field)
                    .label("A field you know well")
                    .placeholder("A field you know well")
                    .on_edit(|s: &mut App| &mut s.ideas.field)
                    .on_submit(|s: &mut App, _| s.add_idea_field())
                    .build(k)
                    .w_full()
                    .key("idea-field"),
            ),
        )
        .child(button(k, "field-add", "Add", ButtonVariant::Neutral, |s, _| s.add_idea_field()));
    col()
        .w_full()
        .gap(12.0)
        .child(heading(k, "Fields you know well"))
        .child(note(k, "An idea is often a problem someone already solved in another field. These are where it looks first."))
        .child(chips)
        .child(add)
}
