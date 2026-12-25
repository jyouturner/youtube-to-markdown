//! Starts `yt2md engine` as a child process and talks to it over localhost.
//!
//! The engine prints one JSON line with its port and a token made for this launch. It stops
//! by itself when our end of its stdin closes, so a crash here never leaves it running.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rune_http::{Client, ClientConfig, ProxyConfig, Request};
use rune_json::Value;

/// Longer than the engine's 25-second wait for a status change.
const HEADER_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_REPLY: usize = 64 * 1024 * 1024;

#[derive(Clone)]
pub struct Engine {
    base: String,
    token: String,
    client: Arc<Client>,
    process: Arc<Mutex<Option<Process>>>,
}

struct Process {
    child: Child,
    stdin: Option<ChildStdin>,
}

pub enum Call {
    Get(String),
    Post(String, Value),
}

/// The interpreter and script to run: the copy inside the app bundle, or, in a
/// development build, this repository's virtualenv.
fn command() -> Result<(PathBuf, PathBuf), String> {
    if let (Some(python), Some(script)) = (std::env::var_os("YT2MD_ENGINE_PYTHON"), std::env::var_os("YT2MD_ENGINE_SCRIPT")) {
        return Ok((python.into(), script.into()));
    }
    let exe = std::env::current_exe().map_err(|e| format!("Can't find this app on disk: {e}"))?;
    // Not on Windows, where this gives a \\?\ path that many programs can't use.
    #[cfg(not(windows))]
    let exe = exe.canonicalize().map_err(|e| format!("Can't find this app on disk: {e}"))?;
    let engine = if cfg!(windows) {
        exe.parent().map(|p| p.join("engine"))
    } else {
        exe.parent().and_then(Path::parent).map(|p| p.join("Resources/engine"))
    };
    if let Some(engine) = engine {
        let python = engine.join(if cfg!(windows) { "python/python.exe" } else { "python/bin/python3" });
        let script = engine.join("youtube_to_markdown.py");
        if python.exists() && script.exists() {
            return Ok((python, script));
        }
    }
    #[cfg(debug_assertions)]
    {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let python = repo.join(if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" });
        let script = repo.join("youtube_to_markdown.py");
        if python.exists() && script.exists() {
            return Ok((python, script));
        }
    }
    Err("The yt2md engine is missing from this app. Reinstall the app and try again.".into())
}

impl Engine {
    pub fn start() -> Result<Engine, String> {
        let (python, script) = command()?;
        let mut cmd = Command::new(&python);
        cmd.arg(&script)
            .args(["engine", "--exit-with-parent"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(engine_log());
        // Nothing may be written inside a signed app bundle.
        cmd.env("PYTHONDONTWRITEBYTECODE", "1");
        // The engine uses its own packages, whatever this computer's Python is set up to load.
        cmd.env("PYTHONNOUSERSITE", "1").env_remove("PYTHONPATH").env_remove("PYTHONHOME");
        // Windows otherwise reads and writes text in the old regional encoding.
        cmd.env("PYTHONUTF8", "1");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        if let Some(home) = home() {
            cmd.current_dir(home);
        }
        if let Some(bin) = script.parent().map(|p| p.join("bin")).filter(|p| p.is_dir()) {
            cmd.env("YT2MD_TOOLS_DIR", bin);
        }
        let mut child = cmd.spawn().map_err(|e| format!("The yt2md engine didn't start: {e}"))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().ok_or("The yt2md engine has no output.")?;
        let mut line = String::new();
        let read = BufReader::new(stdout).read_line(&mut line);
        let hello = read.ok().filter(|n| *n > 0).and_then(|_| rune_json::parse_owned(line.trim()).ok());
        let port = hello.as_ref().and_then(|v| v.get("port")).and_then(Value::as_i64);
        let token = hello.as_ref().and_then(|v| v.get("token")).and_then(Value::as_str);
        let (Some(port), Some(token)) = (port, token) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("The yt2md engine stopped while starting. Details are in {}.", log_path().display()));
        };
        // The engine is always on this computer, so a system proxy must not see these requests.
        let config = ClientConfig::new()
            .proxy(ProxyConfig::None)
            .connect_timeout(Some(Duration::from_secs(5)))
            .header_timeout(Some(HEADER_TIMEOUT))
            .timeout(None);
        Ok(Engine {
            base: format!("http://127.0.0.1:{port}"),
            token: token.to_owned(),
            client: Arc::new(Client::with_config(config)),
            process: Arc::new(Mutex::new(Some(Process { child, stdin }))),
        })
    }

    pub fn call(&self, call: Call) -> Result<Value, String> {
        let request = match call {
            Call::Get(path) => Request::get(format!("{}{path}", self.base)),
            Call::Post(path, body) => Request::post(format!("{}{path}", self.base))
                .header("Content-Type", "application/json")
                .body(body.to_string().into_bytes()),
        }
        .header("Authorization", format!("Bearer {}", self.token));
        let reply = self.client.send(&request).map_err(|e| format!("The yt2md engine didn't answer: {e}"))?;
        let status = u16::from(reply.status());
        let bytes = reply.read_to_end_limited(MAX_REPLY).map_err(|e| format!("The yt2md engine's answer was cut short: {e}"))?;
        let value = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|t| rune_json::parse_owned(t).ok())
            .ok_or_else(|| format!("The yt2md engine sent an answer this app can't read (status {status})."))?;
        if (200..300).contains(&status) {
            return Ok(value);
        }
        Err(value.get("error").and_then(Value::as_str).unwrap_or("The yt2md engine reported an error.").to_owned())
    }

    /// Whether the process has ended, without waiting for it.
    pub fn has_exited(&self) -> bool {
        let mut slot = self.process.lock().unwrap_or_else(|e| e.into_inner());
        slot.as_mut().is_none_or(|p| !matches!(p.child.try_wait(), Ok(None)))
    }

    /// Closes the engine's stdin, which asks it to stop, and gives it a moment to do so.
    pub fn stop(&self) {
        let Some(mut p) = self.process.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        drop(p.stdin.take());
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            if !matches!(p.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let _ = p.child.kill();
        let _ = p.child.wait();
    }
}

/// `~/yt2md`, or the folder `YT2MD_DATA` names.
pub fn data_dir() -> PathBuf {
    std::env::var_os("YT2MD_DATA").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        home().unwrap_or_default().join("yt2md")
    })
}

/// The user's folder. Python's `Path.home()` reads the same variable.
fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

pub fn log_path() -> PathBuf {
    data_dir().join("logs").join("engine.log")
}

fn engine_log() -> Stdio {
    let path = log_path();
    let _ = path.parent().map(std::fs::create_dir_all);
    std::fs::File::create(path).map_or_else(|_| Stdio::null(), Stdio::from)
}
