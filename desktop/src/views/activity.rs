use rune::{El, col, row, text};
use rune_kit::{BarChart, DescriptionList, Kit, SegmentedControl};

use crate::os::COMPUTER;
use super::*;

pub fn view(s: &App, k: &Kit) -> El {
    let a = &s.activity;
    if a.is_null() {
        return middle(k).child(Spinner::new().size(20.0).build(k));
    }
    let windows = list(a, "windows").iter().enumerate().map(|(i, w)| {
        let p = theme::pen(k, [theme::PINK, theme::MINT, theme::SKY, theme::LILAC][i % 4]);
        let calls = num(w, "calls") as i64;
        let label = match st(w, "label") {
            "today" => "Today",
            "7d" => "Last 7 days",
            "30d" => "Last 30 days",
            "all" => "All time",
            other => other,
        };
        col()
            .grow(1.0)
            .w(0.0)
            .gap(3.0)
            .px(16.0)
            .py(14.0)
            .radius(k.radius.lg)
            .fill(p.wash)
            .child(small(k, label).color(p.ink))
            .child(text(usd(num(w, "usd"))).font(title_font(k, 26.0)).color(k.c.text_base))
            .child(small(k, format!("{calls} {}", if calls == 1 { "call" } else { "calls" })).color(p.ink))
    });
    let mut c = page("activity").child(row().w_full().gap(12.0).children(windows)).child(budget(s, k));
    let days = list(a, "daily");
    if days.iter().any(|d| num(d, "usd") > 0.0) {
        let shown = s.bar.and_then(|i| days.get(i));
        let caption = shown.map_or("Spending per day, last 30 days".to_owned(), |d| format!("{}: {}", day(st(d, "day")), usd(num(d, "usd"))));
        c = c.child(
            col().w_full().gap(8.0).child(heading(k, caption)).child(
                BarChart::new("spend")
                    .bars(days.iter().map(|d| {
                        (day(st(d, "day")).split(',').next().unwrap_or("").to_owned(), num(d, "usd") as f32)
                    }))
                    .height(150.0)
                    .color(k.c.bg_accent)
                    .format(|v| usd(f64::from(v)))
                    .hovered(s.bar)
                    .on_hover(|s: &mut App, i| s.bar = i)
                    .label("Spending per day over the last 30 days")
                    .build(k),
            ),
        );
    }
    let filter = SegmentedControl::new(&["All", "Finished", "Failed"], Some(s.runs_filter))
        .label("Which runs to show")
        .fit()
        .on_pick(|s: &mut App, i, _| {
            s.runs_filter = i;
            s.load_activity();
        })
        .build(k);
    let runs = list(a, "runs");
    let mut table = col().w_full();
    if runs.is_empty() {
        table = table.child(note(k, "No runs to show."));
    }
    for r in runs {
        let title = if st(r, "title").is_empty() { st(r, "video_id") } else { st(r, "title") };
        let state = match st(r, "error") {
            _ if num(r, "success") > 0.0 => "",
            "Cancelled" => "Stopped · ",
            _ => "Failed · ",
        };
        table = table.child(
            row()
                .w_full()
                .gap(12.0)
                .py(7.0)
                .items_center()
                .child(stretch(text(title.to_owned()).font(k.ty.ui).color(k.c.text_base).truncate()))
                .child(small(k, format!("{state}{}", day(st(r, "day")))))
                .child(text(num_opt(r, "cost_usd").map_or("—".into(), usd)).font(k.ty.ui).color(k.c.text_base)),
        );
    }
    scrolling("activity", c.child(row().w_full().items_center().child(heading(k, "Runs")).child(spacer()).child(filter)).child(table))
}

fn budget(s: &App, k: &Kit) -> El {
    let b = &s.budget;
    let amount = |key: &str| num_opt(b, key).filter(|v| *v > 0.0).map_or("Not set".to_owned(), usd);
    let spent = num_opt(b, "month_to_date_usd").map_or("Unknown".to_owned(), usd);
    let from = match st(b, "source") {
        "" => String::new(),
        "billing" => format!(" (Anthropic billing, plus this {COMPUTER}'s log for other providers)"),
        _ => format!(" (from this {COMPUTER}'s usage log)"),
    };
    col()
        .w_full()
        .gap(10.0)
        .child(
            DescriptionList::new()
                .item("Spent this month", format!("{spent}{from}"))
                .item("Warn at", amount("warn_usd"))
                .item("Block new digests at", amount("block_usd"))
                .label_width(170.0)
                .build(k),
        )
        .child(small(k, "The limits are budget_warn_usd and budget_block_usd in settings.json, in the library folder.").wrap())
}
