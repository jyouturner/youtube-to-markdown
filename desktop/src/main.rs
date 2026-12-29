//! yt2md as a desktop app: the window, the menu bar (or notification area) icon and the engine's lifetime.
//!
//! The app is screens only. Digests, jobs and costs belong to `yt2md engine`, which this
//! starts as a child process (see `engine.rs`).

#![forbid(unsafe_code)]
// Without this, Windows opens a console window beside the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod engine;
mod model;
mod os;
mod scenes;
mod state;
mod views;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{AppHandle, AppSpec, Chrome, ImageCache, Key, KeyEvent, MediaKey, MenuItem, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx, Waker};

use engine::{Call, Engine};
use state::{App, Link, Route};

pub const APP_ID: &str = "io.github.jyouturner.yt2md";

fn main() {
    rune::set_app_id(APP_ID);
    // The icon build.rs puts in the program file.
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    let headless = rune::is_headless();
    if !headless && !rune::single_instance(APP_ID) {
        return; // the copy already running comes to the front
    }
    let clicked: Arc<Mutex<Option<AppHandle<App>>>> = Arc::default();
    if !headless {
        let clicked = clicked.clone();
        rune_notify::on_click(move |click| {
            let Some(handle) = clicked.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
            let id = click.get("digest").map(str::to_owned);
            let settings = click.get("settings").is_some();
            let ideas = click.get("ideas").is_some();
            handle.open();
            handle.update(move |s, _| match id {
                Some(id) => s.open_digest(&id, model::Tab::Digest, None),
                None if settings => s.go(Route::Settings),
                None if ideas => s.go(Route::Ideas),
                None => s.go(Route::Jobs),
            });
        });
    }
    let spec = AppSpec {
        setup: Some(setup),
        poll: Some(|s: &mut App, _, tx: &mut Tx| s.poll(tx)),
        on_key: Some(on_key),
        min_size: Some((760.0, 520.0)),
        scenes: scenes::ALL,
        ..AppSpec::new("yt2md", (1120.0, 780.0), App::new, views::view)
    };
    let mut app = rune::App::new(spec)
        .chrome(Chrome { full_size_content: true, traffic_lights: Some((16.0, 25.0)), drag_regions: true, ..Chrome::default() })
        .keep_running()
        .media_keys()
        .on_placement(|_, _at, _| {
            #[cfg(debug_assertions)]
            eprintln!("yt2md: window {_at:?}");
            false
        })
        .on_quit(|s: &mut App, _| {
            if let Link::Ready(engine) = &s.link {
                engine.stop();
            }
        })
        .menu_item(MenuItem::new("Add…", |s: &mut App, _| s.open_add(Vec::new())).menu("File").key_equivalent("cmd+n".parse().expect("a valid shortcut")))
        .menu_item(MenuItem::new("Check Subscriptions Now", |s: &mut App, _| s.check_now()).menu("File"));
    if cfg!(windows) {
        // macOS adds these by itself, in the menu named after the app.
        app = app
            .menu_item(MenuItem::separator().menu("File"))
            .menu_item(MenuItem::new("Settings", |s: &mut App, _| s.go(Route::Settings)).menu("File").key_equivalent("cmd+,".parse().expect("a valid shortcut")))
            .menu_item(MenuItem::new("Quit yt2md", |_: &mut App, tx| tx.quit()).menu("File"))
            .menu_item(MenuItem::new("About yt2md", |s: &mut App, _| s.about = true).menu("Help"));
    }
    let handle = app.handle();
    *clicked.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle.clone());
    let tray: Arc<Mutex<Option<Tray>>> = Arc::default();
    if !headless {
        match menu_bar(handle.clone()) {
            Ok(t) => *tray.lock().unwrap_or_else(|e| e.into_inner()) = Some(t),
            Err(e) => eprintln!("yt2md: no menu bar icon: {e}"),
        }
        TRAY.set(tray.clone()).ok();
        let _ = rune::task::spawn("engine start", move || connect(&handle));
    }
    app.run();
    tray.lock().unwrap_or_else(|e| e.into_inner()).take();
}

static TRAY: std::sync::OnceLock<Arc<Mutex<Option<Tray>>>> = std::sync::OnceLock::new();

fn setup(s: &mut App, waker: Waker) {
    s.cache = Some(ImageCache::new(waker.clone()));
    s.waker = Some(waker);
    // A snapshot scene opens its digest before this runs.
    s.load_images();
    s.load_covers();
}

/// Starts the engine again after it stopped.
pub fn start_engine(s: &mut App) {
    s.link = Link::Starting;
    let Some(handle) = s.handle.clone() else { return };
    let _ = rune::task::spawn("engine start", move || connect(&handle));
}

/// Starts the engine, then follows its status until it goes away.
fn connect(handle: &AppHandle<App>) {
    let started = Engine::start();
    let engine = started.as_ref().ok().cloned();
    let own = handle.clone();
    handle.update(move |s, _| {
        s.handle = Some(own);
        s.connected(started);
        refresh_tray(s);
    });
    let Some(engine) = engine else { return };
    let mut rev = String::new();
    loop {
        match engine.call(Call::Get(format!("/status?rev={}&wait=25", model::encode(&rev)))) {
            Ok(v) => {
                let fresh = v.get("rev").map_or(String::new(), |r| r.as_str().map_or_else(|| r.to_string(), str::to_owned));
                let changed = fresh != rev;
                rev = fresh;
                if changed {
                    handle.update(move |s, _| {
                        s.apply_status(&v);
                        refresh_tray(s);
                    });
                }
            }
            Err(e) => {
                std::thread::sleep(Duration::from_millis(500));
                if engine.has_exited() {
                    let why = format!("{e} Details are in {}.", engine::log_path().display());
                    handle.update(move |s, _| {
                        s.link = Link::Down(why);
                        refresh_tray(s);
                    });
                    return;
                }
            }
        }
    }
}

fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if rune_kit::shell::is_sidebar_toggle(ev) {
        s.sidebar.toggle();
        return true;
    }
    match ev.key {
        Key::Command('n') => s.open_add(Vec::new()),
        Key::Command('f') if s.route == Route::Discover => tx.focus_when_shown("discover-search", true),
        Key::Command('f') if s.route == Route::Ask => tx.focus_when_shown("ask-question", true),
        Key::Command('f') => {
            if s.route != Route::Library {
                s.go(Route::Library);
            }
            tx.focus_when_shown("search", true);
        }
        Key::Command(',') => s.go(Route::Settings),
        Key::Command('w') => tx.close_window(),
        Key::Command('[') if s.route == Route::Reader => s.go(Route::Library),
        // The debug socket can press keys but not the window's own buttons.
        #[cfg(debug_assertions)]
        Key::Command('m') => tx.minimize(),
        Key::Media(MediaKey::PlayPause) => s.toggle_play(|r| r.voice().or(r.video()), tx),
        _ => return false,
    }
    true
}

// ---- menu bar ----

fn tray_menu(s: &App) -> Vec<TrayItem> {
    let running = s.jobs.iter().filter(|j| j.running()).count();
    let status = match &s.link {
        Link::Starting => "Starting".to_owned(),
        Link::Down(_) => "Stopped".to_owned(),
        Link::Ready(_) if running > 0 => format!("{running} running"),
        Link::Ready(_) if s.polling => "Checking subscriptions".to_owned(),
        Link::Ready(_) => format!("{} unread", s.unread),
    };
    vec![
        TrayItem::Action { id: String::new(), label: status, enabled: false },
        TrayItem::Separator,
        TrayItem::action("open", "Open yt2md"),
        TrayItem::action("add", "Add Video…"),
        TrayItem::action("check", "Check Subscriptions Now"),
        TrayItem::action("subscriptions", "Subscriptions…"),
        TrayItem::Separator,
        TrayItem::action("about", "About yt2md"),
        TrayItem::action("quit", "Quit yt2md"),
    ]
}

fn refresh_tray(s: &mut App) {
    let running = s.jobs.iter().filter(|j| j.running()).count();
    let key = format!("{running} {} {} {}", s.unread, s.polling, matches!(s.link, Link::Ready(_)));
    if key == s.tray_key {
        return;
    }
    s.tray_key = key;
    let Some(slot) = TRAY.get() else { return };
    if let Some(tray) = slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        tray.set_menu(tray_menu(s));
    }
}

fn menu_bar(handle: AppHandle<App>) -> Result<Tray, String> {
    let spec = TraySpec::new("yt2md", "yt2md", tray_icon()).tooltip("yt2md").menu(tray_menu(&App::new()));
    Tray::new(spec, move |event| {
        let TrayEvent::Menu(id) = event else { return };
        match id.as_str() {
            "open" => handle.open(),
            "add" => {
                handle.open();
                handle.update(|s, _| s.open_add(Vec::new()));
            }
            "subscriptions" => {
                handle.open();
                handle.update(|s, _| s.go(Route::Subscriptions));
            }
            "about" => {
                handle.open();
                handle.update(|s, _| s.about = true);
            }
            "check" => handle.update(|s, _| s.check_now()),
            "quit" => handle.quit(),
            _ => {}
        }
    })
    .map_err(|e| e.to_string())
}

/// A page with a play mark, 22 pt at 2x, drawn here so no image file is needed.
fn tray_icon() -> TrayIcon {
    const N: usize = 44;
    let mut px = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Rounded page outline, 26 x 32.
            let (dx, dy) = ((fx - 22.0).abs() - 8.0, (fy - 22.0).abs() - 11.0);
            let d = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - 5.0;
            let outline = 1.0 - (d.abs() - 0.7).clamp(0.0, 1.0);
            // Triangle pointing right, centred a little right of the middle.
            let edge = (28.5 - fx) * 0.75 - (fy - 22.0).abs();
            let play = edge.min(fx - 18.0).clamp(0.0, 1.0);
            px[(y * N + x) * 4 + 3] = (outline.max(play) * 255.0) as u8;
        }
    }
    TrayIcon::rgba(N as u32, N as u32, px).template(true)
}
