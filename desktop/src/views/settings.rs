use rune::{El, TextEdit, col, el, row, text};
use rune_json::Value;
use rune_kit::{ButtonVariant, Field, Kit, TextInput};

use super::subscriptions::choice;
use super::*;

pub fn view(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(v) = s.settings.get("values") else { return middle(k).child(Spinner::new().size(20.0).build(k)) };
    let mut pick = |key: &'static str, label: &str| {
        let ids = s.settings.get("choices").map_or(Vec::new(), |c| strings(c, key));
        let names: Vec<String> = ids.iter().map(|id| option_name(key, id)).collect();
        let current = option_name(key, st(v, key));
        let ids2 = ids.clone();
        let names2 = names.clone();
        choice(s, k, layer, key, label, &names, &current, move |s, name| {
            if let Some(id) = names2.iter().position(|n| n == name).and_then(|i| ids2.get(i)) {
                s.save_setting(key, Value::from(id.as_str()));
            }
        })
    };
    let group = |title: &str| col().w_full().gap(14.0).child(heading(k, title));
    let claude = group("Claude")
        .child(key_field(s, k))
        .child(pick("llm_backend", "Write digests with"))
        .child(field(k, "Digest model", "digest_model", &s.edits.digest_model, |s| &mut s.edits.digest_model))
        .child(field(k, "Panel model (the largest cost)", "panel_model", &s.edits.panel_model, |s| &mut s.edits.panel_model))
        .child(
            switch(
                k,
                "claude_code_vision",
                "Let Claude Code look at frames",
                "Better pictures in digests, but slower. Only used when Claude Code writes them.",
                flag(v, "claude_code_vision"),
                |s| {
                    let on = s.settings.get("values").is_some_and(|v| flag(v, "claude_code_vision"));
                    s.save_setting("claude_code_vision", Value::from(!on));
                },
            ),
        );
    let videos = group("Videos")
        .child(pick("digest_language", "Digest language"))
        .child(pick("cookies_from_browser", "Use YouTube cookies from"))
        .child(pick("whisper_model", "Speech recognition model"));
    let mut speech = group("Spoken versions").child(pick("tts_provider", "Voice service"));
    speech = if st(v, "tts_provider") == "elevenlabs" {
        speech
            .child(field(k, "ElevenLabs voice ID", "elevenlabs_voice_id", &s.edits.eleven_voice, |s| &mut s.edits.eleven_voice))
            .child(field(k, "ElevenLabs model", "elevenlabs_model", &s.edits.eleven_model, |s| &mut s.edits.eleven_model))
    } else {
        speech
            .child(field(k, "Voice", "tts_voice", &s.edits.voice, |s| &mut s.edits.voice))
            .child(field(k, "Words per minute", "tts_rate", &s.edits.rate, |s| &mut s.edits.rate))
    };
    let mut app = group("This app");
    if let Some(on) = s.login_item {
        app = app.child(switch(k, "login-item", "Open at login", "Keeps subscriptions checked from the menu bar.", on, |s| {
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
            .child(button(k, "show-folder", "Show in Finder", ButtonVariant::Neutral, move |_, tx| {
                let _ = tx.reveal_path(&folder);
            }))
            .child(button(k, "to-setup", "Check setup", ButtonVariant::Neutral, |s, _| s.go(Route::Setup))),
    );
    scrolling("settings", page("settings").gap(32.0).child(claude).child(videos).child(speech).child(app))
}

/// Saves with Return or the button beside it, so a half-typed value is never stored.
fn field(k: &Kit, label: &str, key: &'static str, edit: &TextEdit, at: fn(&mut App) -> &mut TextEdit) -> El {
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
                .child(Field::new().label(label).control(TextInput::new(edit).label(label).placeholder(if key.starts_with("tts_") { "System default" } else { "" }).on_edit(at).on_submit(move |s: &mut App, _| save(s)).build(k).w_full().key(key)).build(k).w_full()),
        )
        .child(button(k, &format!("save-{key}"), "Save", ButtonVariant::Neutral, move |s, _| save(s)))
}

pub fn key_field(s: &App, k: &Kit) -> El {
    let saved = st(&s.settings, "api_key");
    let mut c = col().w_full().gap(8.0);
    if !saved.is_empty() {
        c = c.child(text(format!("Saved key: {saved}")).font(k.ty.ui).color(k.c.text_muted));
    }
    c.child(
        row()
            .w_full()
            .gap(8.0)
            .items_end()
            .child(
                el().grow(1.0).shrink().min_w(0.0).child(
                    Field::new()
                        .label(if saved.is_empty() { "API key" } else { "Replace with a new key" })
                        .control(
                            TextInput::new(&s.edits.api_key)
                                .label("Anthropic API key")
                                .placeholder("sk-ant-…")
                                .secure()
                                .on_edit(|s: &mut App| &mut s.edits.api_key)
                                .on_submit(|s: &mut App, _| s.save_key())
                                .build(k)
                                .w_full()
                                .key("api-key"),
                        )
                        .build(k)
                        .w_full(),
                ),
            )
            .child(button(k, "save-api-key", if s.saving_key { "Checking…" } else { "Check and save" }, ButtonVariant::Neutral, |s, _| s.save_key())),
    )
    .child(small(k, "Checking a key makes one tiny paid request to Anthropic."))
}

fn option_name(key: &str, id: &str) -> String {
    match (key, id) {
        ("llm_backend", id) => setup::backend_name(id).to_owned(),
        ("cookies_from_browser", "") => "No browser".into(),
        ("digest_language", "auto") => "Same as the video".into(),
        ("digest_language", "en") => "English".into(),
        ("tts_provider", "macos") => "This Mac's voices".into(),
        ("tts_provider", "elevenlabs") => "ElevenLabs".into(),
        ("cookies_from_browser", id) => id[..1].to_uppercase() + &id[1..],
        (_, id) => id.to_owned(),
    }
}
