//! The engine's JSON, read into the few shapes the screens need.

use rune_json::Value;

pub fn st<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn num_opt(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

/// `[width, height]` in pixels, if both are usable.
pub fn picture_size(v: &Value) -> Option<[f32; 2]> {
    let side = |i: usize| v.as_array()?.get(i)?.as_f64().filter(|x| *x >= 1.0).map(|x| x as f32);
    Some([side(0)?, side(1)?])
}

pub fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).unwrap_or(&[])
}

pub fn strings(v: &Value, key: &str) -> Vec<String> {
    list(v, key).iter().filter_map(Value::as_str).map(str::to_owned).collect()
}

pub fn obj<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(fields.map(|(k, v)| (k.to_owned(), v)).into())
}

#[derive(Clone, Default, PartialEq)]
pub struct Digest {
    pub id: String,
    pub title: String,
    pub url: String,
    pub channel: String,
    pub published: String,
    pub read: bool,
    pub saved: bool,
    pub dismissed: bool,
    pub local: bool,
    pub topics: Vec<String>,
    /// Path of the picture that stands for it, or empty.
    pub cover: String,
}

impl Digest {
    pub fn from(v: &Value) -> Digest {
        Digest {
            id: st(v, "id").into(),
            title: st(v, "title").into(),
            url: st(v, "url").into(),
            channel: st(v, "channel").into(),
            published: day(st(v, "published_at")),
            cover: st(v, "cover").into(),
            read: flag(v, "read"),
            saved: flag(v, "user_saved"),
            dismissed: flag(v, "user_dismissed"),
            local: st(v, "id").starts_with("local-"),
            topics: strings(v, "topics"),
        }
    }

    /// "Channel · Dec 24, 2026", or "Local recording · …".
    pub fn byline(&self) -> String {
        let from = if self.local {
            "Local recording"
        } else if self.channel.is_empty() {
            "YouTube"
        } else {
            &self.channel
        };
        if self.published.is_empty() { from.to_owned() } else { format!("{from} · {}", self.published) }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Job {
    pub id: i64,
    pub video_id: String,
    pub kind: String,
    pub title: String,
    pub phase: String,
    /// What it's doing now, in plain words.
    pub doing: String,
    /// Which of `steps` it's on, from 1. Both are 0 for work without steps.
    pub step: usize,
    pub steps: usize,
    /// How much of the video has arrived, while it downloads.
    pub percent: Option<f64>,
    pub cover: String,
    pub error: String,
    pub started_at: f64,
    pub ended_at: f64,
    pub can_cancel: bool,
}

impl Job {
    pub fn from(v: &Value) -> Job {
        Job {
            id: num(v, "id") as i64,
            video_id: st(v, "video_id").into(),
            kind: st(v, "kind").into(),
            title: st(v, "title").into(),
            phase: st(v, "phase").into(),
            doing: st(v, "doing").into(),
            step: num(v, "step") as usize,
            steps: num(v, "steps") as usize,
            percent: num_opt(v, "percent"),
            cover: st(v, "cover").into(),
            error: st(v, "error").into(),
            started_at: num(v, "started_at"),
            ended_at: num(v, "ended_at"),
            can_cancel: flag(v, "can_cancel"),
        }
    }

    pub fn running(&self) -> bool {
        self.phase == "running"
    }

    pub fn failed(&self) -> bool {
        self.phase == "error"
    }

    /// "Downloading 42%", "Writing the panel".
    pub fn now_doing(&self) -> String {
        match self.percent {
            _ if self.doing.is_empty() => "Running".into(),
            Some(p) => format!("{} {p:.0}%", self.doing),
            None => self.doing.clone(),
        }
    }

    /// What it makes, as a noun: "Digest", "Panel", …
    pub fn what(&self) -> &'static str {
        match self.kind.as_str() {
            "digest" => "Digest",
            "panel" => "Panel",
            "takeaway" => "Takeaway",
            "slides" => "Slides",
            "playback" => "Playable copy",
            "backfill" => "Backfill",
            "poll" => "Subscription check",
            "idea" => "Idea",
            k if k.starts_with("audio") => "Audio",
            _ => "Job",
        }
    }

    pub fn name(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if !self.video_id.is_empty() {
            &self.video_id
        } else {
            self.what()
        }
    }
}

/// A video on YouTube, from a search or a subscription.
#[derive(Clone, Default)]
pub struct Found {
    pub id: String,
    pub title: String,
    pub url: String,
    pub channel: String,
    pub duration: Option<f64>,
    pub published: Option<f64>,
    pub views: Option<f64>,
    pub cover: String,
}

impl Found {
    pub fn from(v: &Value) -> Found {
        Found {
            id: st(v, "id").into(),
            title: st(v, "title").into(),
            url: st(v, "url").into(),
            channel: st(v, "channel").into(),
            duration: num_opt(v, "duration_secs").filter(|d| *d > 0.0),
            published: num_opt(v, "published_ts"),
            views: num_opt(v, "views"),
            cover: st(v, "cover").into(),
        }
    }

    /// "Channel · 3 weeks ago · 42K views", with whatever is known.
    pub fn byline(&self) -> String {
        let channel = Some(self.channel.clone()).filter(|c| !c.is_empty());
        let views = self.views.map(|v| if v == 1.0 { "1 view".into() } else { format!("{} views", count(v)) });
        [channel, self.published.map(ago), views].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

/// A passage an answer cites, with the number it is cited by.
pub struct Source {
    pub n: u64,
    pub hit: Hit,
}

/// What the library said to a question.
pub struct Answer {
    /// "ok", "nothing" (no passage matched, no AI used) or "blocked" (the budget is used up).
    pub status: String,
    pub markdown: String,
    pub sources: Vec<Source>,
    pub usd: f64,
}

impl Answer {
    pub fn from(v: &Value) -> Answer {
        Answer {
            status: st(v, "status").into(),
            markdown: st(v, if st(v, "markdown").is_empty() { "answer" } else { "markdown" }).into(),
            sources: list(v, "sources").iter().map(|p| Source { n: num(p, "n") as u64, hit: Hit::from(p) }).collect(),
            usd: num(v, "cost_usd"),
        }
    }
}

#[derive(Clone, Default)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub section: String,
    pub snippet: String,
}

impl Hit {
    pub fn from(v: &Value) -> Hit {
        Hit { id: st(v, "digest_id").into(), title: st(v, "title").into(), section: st(v, "section").into(), snippet: st(v, "snippet").into() }
    }

    /// Which tab the hit is on, and the second it starts at for a transcript hit.
    pub fn target(&self) -> (Tab, Option<f64>) {
        match self.section.split_once(':') {
            Some(("transcript", range)) => (Tab::Transcript, range.split('-').next().and_then(|s| s.parse().ok())),
            _ if self.section.starts_with("panel") => (Tab::Panel, None),
            _ if self.section.starts_with("takeaway") => (Tab::Takeaway, None),
            _ => (Tab::Digest, None),
        }
    }

    pub fn place(&self) -> String {
        match self.target() {
            (Tab::Transcript, Some(t)) => format!("Transcript, {}", clock(t)),
            (tab, _) => tab.label().to_owned(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Digest,
    Panel,
    Takeaway,
    Transcript,
    Slides,
    Audio,
}

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Digest, Tab::Panel, Tab::Takeaway, Tab::Transcript, Tab::Slides, Tab::Audio];
    /// The ones that are text, which a Markdown file can hold.
    pub const TEXTS: [Tab; 4] = [Tab::Digest, Tab::Panel, Tab::Takeaway, Tab::Transcript];
    /// The texts that can be read aloud.
    pub const SPOKEN: [Tab; 3] = [Tab::Digest, Tab::Panel, Tab::Takeaway];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Digest => "Digest",
            Tab::Panel => "Panel",
            Tab::Takeaway => "Takeaway",
            Tab::Transcript => "Transcript",
            Tab::Slides => "Slides",
            Tab::Audio => "Audio",
        }
    }

    /// Its name in the engine.
    pub fn key(self) -> &'static str {
        match self {
            Tab::Digest => "digest",
            Tab::Panel => "panel",
            Tab::Takeaway => "takeaway",
            Tab::Transcript => "transcript",
            Tab::Slides => "slides",
            Tab::Audio => "audio",
        }
    }
}

/// A subscription's link without the part they all share.
pub fn channel_name(url: &str) -> &str {
    url.trim_start_matches("https://www.youtube.com/").trim_end_matches("/videos")
}

/// `1:04`, `1:02:09`.
pub fn clock(seconds: f64) -> String {
    let t = seconds.max(0.0) as u64;
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// `12,480`.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `$0.62`; `<$0.01` for a cost too small to show.
pub fn usd(v: f64) -> String {
    if v > 0.0 && v < 0.01 { "<$0.01".into() } else { format!("${v:.2}") }
}

/// `2026-12-24…` as `Dec 24, 2026`; anything else unchanged.
pub fn day(iso: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut parts = iso.get(..10).unwrap_or("").split('-');
    let (y, m, d) = (parts.next(), parts.next(), parts.next());
    let month = m.and_then(|m| m.parse::<usize>().ok()).and_then(|m| MONTHS.get(m.wrapping_sub(1)));
    match (y, month, d.and_then(|d| d.parse::<u32>().ok())) {
        (Some(y), Some(month), Some(d)) => format!("{month} {d}, {y}"),
        _ => iso.to_owned(),
    }
}

pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// "just now", "4 min ago", "in 2 hr" for a Unix time.
pub fn relative(at: f64) -> String {
    let delta = now() - at;
    let secs = delta.abs();
    let amount = match secs {
        s if s < 60.0 => return if delta >= 0.0 { "just now".into() } else { "in a moment".into() },
        s if s < 3600.0 => format!("{} min", (s / 60.0) as u64),
        s if s < 86400.0 => format!("{} hr", (s / 3600.0) as u64),
        s => match (s / 86400.0) as u64 {
            1 => "1 day".into(),
            n => format!("{n} days"),
        },
    };
    if delta >= 0.0 { format!("{amount} ago") } else { format!("in {amount}") }
}

/// Like `relative` for something past, but in weeks, months and years too.
pub fn ago(at: f64) -> String {
    let days = ((now() - at) / 86400.0).max(0.0) as u64;
    let (n, unit) = match days {
        0 => return relative(at.min(now())),
        1..7 => (days, "day"),
        7..30 => (days / 7, "week"),
        30..365 => (days / 30, "month"),
        _ => (days / 365, "year"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// `942`, `42K`, `1.2M`: rounded down, as YouTube does.
pub fn count(n: f64) -> String {
    let short = |x: f64, unit: &str| if x < 10.0 { format!("{}{unit}", (x * 10.0).floor() / 10.0) } else { format!("{}{unit}", x as u64) };
    match n {
        n if n >= 1e9 => short(n / 1e9, "B"),
        n if n >= 1e6 => short(n / 1e6, "M"),
        n if n >= 1e3 => short(n / 1e3, "K"),
        n => format!("{}", n.max(0.0) as u64),
    }
}

/// Bytes a URL path or query value may keep; the rest are percent-encoded.
pub fn encode(s: &str) -> String {
    s.bytes().fold(String::with_capacity(s.len()), |mut out, b| {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
        out
    })
}

/// The local image paths a Markdown document shows: `![alt](path)`.
pub fn image_paths(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = md;
    while let Some(start) = rest.find("![") {
        rest = &rest[start + 2..];
        let Some(open) = rest.find("](") else { break };
        let after = &rest[open + 2..];
        let Some(close) = after.find(')') else { break };
        let src = after[..close].split(" \"").next().unwrap_or("").trim().trim_matches(['<', '>']);
        if !src.is_empty() && !src.contains("://") {
            out.push(src.to_owned());
        }
        rest = &after[close..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(clock(64.9), "1:04");
        assert_eq!(clock(3729.0), "1:02:09");
        assert_eq!(usd(0.004), "<$0.01");
        assert_eq!(usd(0.0), "$0.00");
        assert_eq!(day("2026-12-04T10:00:00Z"), "Dec 4, 2026");
        assert_eq!(day("20261204"), "20261204");
        assert_eq!(encode("a b/é"), "a%20b%2F%C3%A9");
    }

    #[test]
    fn found_videos_say_how_old_and_popular_they_are() {
        let days = |n: f64| ago(now() - n * 86400.0 - 5.0);
        assert_eq!([days(1.0), days(13.0), days(61.0), days(1462.0)], ["1 day ago", "1 week ago", "2 months ago", "4 years ago"]);
        assert_eq!(ago(now() + 50.0), "just now");
        assert_eq!([942.0, 1000.0, 1990.0, 42_647.0, 1_250_000.0].map(count), ["942", "1K", "1.9K", "42K", "1.2M"]);
        let v = Found { channel: "TED".into(), views: Some(1.0), ..Found::default() };
        assert_eq!(v.byline(), "TED · 1 view");
    }

    #[test]
    fn finds_images() {
        let md = "x ![a](digest_images/1.jpg) and ![b](<two.png>) ![c](https://e.com/x.png) [d](e.jpg)";
        assert_eq!(image_paths(md), ["digest_images/1.jpg", "two.png"]);
    }

    #[test]
    fn search_hits_point_at_a_place() {
        let hit = Hit { section: "transcript:747-843".into(), ..Hit::default() };
        assert_eq!(hit.target(), (Tab::Transcript, Some(747.0)));
        assert_eq!(hit.place(), "Transcript, 12:27");
    }
}
