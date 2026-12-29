use rune::{El, TextEdit, col, el, row};
use rune_json::Value;
use rune_kit::{ButtonVariant, Field, Kit, TextInput};

use crate::os::{COMPUTER, SHOW_FOLDER, TRAY};
use super::subscriptions::choice;
use super::*;

pub fn view(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(v) = s.settings.get("values") else { return middle(k).child(Spinner::new().size(20.0).build(k)) };
    let mut pick = |key: &'static str, label: &str| {
        // Models come with their names and prices; the other lists are named here.
        let models = s.settings.get("model_options").map_or(&[][..], |m| list(m, key));
        let ids = if models.is_empty() {
            s.settings.get("choices").map_or(Vec::new(), |c| strings(c, key))
        } else {
            models.iter().map(|m| st(m, "id").to_owned()).collect()
        };
        let name = |id: &str| match models.iter().find(|m| st(m, "id") == id) {
            Some(m) => st(m, "label").to_owned(),
            None if key == "llm_backend" => provider_name(s, id),
            None => option_name(key, id),
        };
        let names: Vec<String> = ids.iter().map(|id| name(id)).collect();
        let current = name(st(v, key));
        let ids2 = ids.clone();
        let names2 = names.clone();
        choice(s, k, layer, key, label, &names, &current, move |s, name| {
            if let Some(id) = names2.iter().position(|n| n == name).and_then(|i| ids2.get(i)) {
                s.save_setting(key, Value::from(id.as_str()));
            }
        })
    };
    let group = |title: &str| col().w_full().gap(14.0).child(heading(k, title));
    let provider = group("AI provider")
        .child(key_fields(s, k))
        .child(pick("llm_backend", "Write digests with"))
        .child(pick("digest_model", "Digest model"))
        .child(pick("panel_model", "Panel model (the largest cost)"))
        .child(prices(s, k))
        .child(saving(s, k));
    let videos = group("Videos")
        .child(pick("digest_language", "Digest language"))
        .child(pick("cookies_from_browser", "Use YouTube cookies from"))
        .child(pick("whisper_model", "Speech recognition model"));
    let mut speech = group("Spoken versions").child(pick("tts_provider", "Voice service"));
    speech = if st(v, "tts_provider") == "elevenlabs" {
        speech
            .child(field(k, "ElevenLabs voice ID", "elevenlabs_voice_id", "", &s.edits.eleven_voice, |s| &mut s.edits.eleven_voice))
            .child(field(k, "ElevenLabs model", "elevenlabs_model", "", &s.edits.eleven_model, |s| &mut s.edits.eleven_model))
    } else {
        speech
            .child(field(k, "Voice", "tts_voice", "System default", &s.edits.voice, |s| &mut s.edits.voice))
            .child(field(k, "Words per minute", "tts_rate", "System default", &s.edits.rate, |s| &mut s.edits.rate))
    };
    let mut app = group("This app");
    if let Some(on) = s.login_item {
        app = app.child(switch(k, "login-item", "Open at login", &format!("Keeps subscriptions checked from the {TRAY}."), on, |s| {
            let on = s.login_item == Some(true);
            s.set_login_item(!on);
        }));
    }
    let folder = st(&s.settings, "data_dir").to_owned();
    app = app.child(
        row()
            .w_full()
            .gap(12.0)
            .items_center()
            .child(stretch(small(k, format!("Library folder: {folder}")).truncate()))
            .child(button(k, "show-folder", SHOW_FOLDER, ButtonVariant::Neutral, move |_, tx| {
                let _ = tx.reveal_path(&folder);
            }))
            .child(button(k, "to-setup", "Check setup", ButtonVariant::Neutral, |s, _| s.go(Route::Setup))),
    );
    app = app.child(
        row()
            .w_full()
            .gap(12.0)
            .items_center()
            .child(stretch(small(k, format!("Version {}", about::VERSION))))
            .child(button(k, "about", "About yt2md", ButtonVariant::Neutral, |s, _| s.about = true)),
    );
    scrolling("settings", page("settings").gap(32.0).child(provider).child(videos).child(speech).child(app))
}

/// What the figures beside the models mean and where they come from.
fn prices(s: &App, k: &Kit) -> El {
    let Some(p) = s.settings.get("prices") else { return el() };
    let url = st(p, "url").to_owned();
    let mut c = col().w_full().gap(6.0).child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(col().grow(1.0).shrink().min_w(0.0).child(
                small(k, format!("Prices are US dollars per million tokens read / written. {}", st(p, "text"))).wrap(),
            ))
            .child(button(k, "check-prices", if s.checking_prices { "Checking…" } else { "Check now" }, ButtonVariant::Neutral, |s, _| s.check_prices()))
            .child(button(k, "price-page", "See the page", ButtonVariant::Ghost, move |_, tx| {
                let _ = tx.open_url(&url);
            })),
    );
    if !st(p, "problem").is_empty() {
        c = c.child(small(k, st(p, "problem")).color(k.c.danger.fg).wrap());
    }
    c
}

/// The switch that lets recommended models move to cheaper ones, and what it does today.
fn saving(s: &App, k: &Kit) -> El {
    let Some(v) = s.settings.get("saving") else { return el() };
    let mut c = col()
        .w_full()
        .gap(6.0)
        .child(switch(
            k,
            "saving-mode",
            "Saving mode",
            "Moves to a newer model of the same kind when that makes digests cheaper, and tells you. Results may read a little differently. Models you chose yourself stay.",
            flag(v, "on"),
            |s| {
                let on = s.settings.get("saving").is_some_and(|v| flag(v, "on"));
                s.save_setting("saving_mode", Value::from(if on { "off" } else { "on" }));
            },
        ))
        .child(small(k, st(v, "text")).wrap());
    if !st(v, "last").is_empty() {
        c = c.child(small(k, st(v, "last")).wrap());
    }
    c
}

/// Saves with Return or the button beside it, so a half-typed value is never stored.
fn field(k: &Kit, label: &str, key: &'static str, empty: &str, edit: &TextEdit, at: fn(&mut App) -> &mut TextEdit) -> El {
    let save = move |s: &mut App| {
        let typed = at(s).text.trim().to_owned();
        s.save_setting(key, Value::from(typed));
    };
    row()
        .w_full()
        .gap(8.0)
        .items_end()
        .child(
            el().grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(Field::new().label(label).control(TextInput::new(edit).label(label).placeholder(empty).on_edit(at).on_submit(move |s: &mut App, _| save(s)).build(k).w_full().key(key)).build(k).w_full()),
        )
        .child(button(k, &format!("save-{key}"), "Save", ButtonVariant::Neutral, move |s, _| save(s)))
}

/// One box per provider: what is saved, where to get a key, and what a digest costs there.
pub fn key_fields(s: &App, k: &Kit) -> El {
    let keys = list(&s.settings, "api_keys").iter().zip(&s.edits.keys).enumerate();
    col().w_full().gap(18.0).children(keys.map(|(i, (p, edit))| key_field(s, k, i, p, edit))).child(small(k, "Checking a key is free."))
}

fn key_field(s: &App, k: &Kit, i: usize, p: &Value, edit: &TextEdit) -> El {
    let (id, name, saved, url) = (st(p, "id"), st(p, "label"), st(p, "saved"), st(p, "key_url").to_owned());
    let label = if saved.is_empty() { format!("{name} API key") } else { format!("{name} API key (saved: {saved})") };
    let input = TextInput::new(edit)
        .label(format!("{name} API key"))
        .placeholder(if saved.is_empty() { st(p, "placeholder") } else { "Paste a new key to replace it" })
        .secure()
        .on_edit(move |s: &mut App| &mut s.edits.keys[i])
        .on_submit(move |s: &mut App, _| s.save_key(i))
        .build(k)
        .w_full()
        .key(format!("api-key-{id}"));
    let checking = s.saving_key == Some(i);
    col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_end()
                .child(el().grow(1.0).shrink().min_w(0.0).child(Field::new().label(label).control(input).build(k).w_full()))
                .child(button(k, &format!("save-key-{id}"), if checking { "Checking…" } else { "Check and save" }, ButtonVariant::Neutral, move |s, _| s.save_key(i)))
                .child(button(k, &format!("get-key-{id}"), "Get a key", ButtonVariant::Ghost, move |_, tx| {
                    let _ = tx.open_url(&url);
                })),
        )
        .child(small(k, st(p, "note")).wrap())
}

fn provider_name(s: &App, id: &str) -> String {
    if id == "auto" {
        return "Whichever has a key".into();
    }
    list(&s.settings, "api_keys").iter().find(|p| st(p, "id") == id).map_or(id, |p| st(p, "label")).to_owned()
}

fn option_name(key: &str, id: &str) -> String {
    match (key, id) {
        ("cookies_from_browser", "") => "No browser".into(),
        ("digest_language", "auto") => "Same as the video".into(),
        ("digest_language", "en") => "English".into(),
        ("tts_provider", "macos") => format!("This {COMPUTER}'s voices"),
        ("tts_provider", "elevenlabs") => "ElevenLabs".into(),
        ("cookies_from_browser", id) => id[..1].to_uppercase() + &id[1..],
        (_, id) => id.to_owned(),
    }
}
