# yt2md for Mac and Windows

A native window onto the same `~/yt2md` library as the command line. It is
written in Rust with
[Rune](https://github.com/anomalyco/rune), and starts the Python code as a
local engine.

```
yt2md app ── starts ──> yt2md engine ──> ~/yt2md
 screens                 127.0.0.1, random port, new token each launch
```

**Where things go.** Digest, cost, budget and job logic lives in
`../youtube_to_markdown.py`. The code here only draws screens and sends
requests. If a screen needs a new number, add it to an engine route.

## Run it while developing

You need an Apple silicon Mac or 64-bit Windows, `uv sync` done in the folder
above, and the Rust version in `rust-toolchain.toml`. Windows also needs Visual
Studio's "Desktop development with C++". The first command below is only needed to
package the Mac app.

```bash
cargo install --git https://github.com/anomalyco/rune --rev fe9b5cfd5409a32d66958d3ecad4645197ae2c75 rune-cli --root .tools --locked
YT2MD_DATA=/path/to/a/copy cargo run
```

Set `YT2MD_DATA` to a copy of your library while testing. Without it, a
development build works on your real one, and digests cost money.

If `cargo` or `codesign` complains about the Xcode licence, either accept it
(`sudo xcodebuild -license`) or put
`DEVELOPER_DIR=/Library/Developer/CommandLineTools` in front of the command.

| File | What it holds |
|---|---|
| `src/engine.rs` | Finds, starts, calls and stops the engine |
| `src/state.rs` | Everything the app knows, and what each button does |
| `src/model.rs` | The engine's JSON as Rust types |
| `src/views/` | One file per screen; all colours are in `theme.rs` |
| `src/os.rs` | Words that differ between macOS and Windows |
| `src/scenes.rs` | Sample screens for pictures without opening a window |

## Check it

```bash
cargo test
uv run --project .. python ../tests/check_engine.py
target/debug/yt2md-desktop --list-scenes
target/debug/yt2md-desktop --snap reader.png --scene reader --settle --size 1120x780
```

The engine check uses a throwaway library and stand-ins for the AI providers, so it is
free. Scenes read whatever library `YT2MD_DATA` points at.

To press things and read what the screen then shows, without a window:

```bash
python3 ../tests/try_app.py reader click:save --expect "Unsave"
```

`FEATURES.md` lists what is on the library, reader and Ideas screens and the steps that
check each. `python3 ../tests/check_rules.py` fails when that list and the app disagree.

## Package it

```bash
./package.sh
```

This puts `yt2md.app` and `yt2md.dmg` in `dist/`. The app carries its own
Python, ffmpeg, ffprobe and Deno, listed with checksums in
`packaging/tools.txt`. The Whisper model is downloaded the first time a
recording without captions is digested.

Check the result with its own engine:

```bash
uv run --project .. python ../tests/check_engine.py dist/yt2md.app
```

Signing goes from the inside out: each engine file, then the app. Without a
Developer ID, other Macs block the app until its owner chooses Open Anyway in
System Settings. With an Apple Developer membership:

```bash
APPLE_SIGN_IDENTITY="Developer ID Application: …" APPLE_NOTARY_PROFILE=… ./package.sh
```

The ffmpeg build is GPL version 3, so sharing the app means offering ffmpeg's
source too. `packaging/THIRD-PARTY.md` does that; keep its links in step with
`tools.txt`, `tools-windows.txt` and the locked version of PyAV.

### Windows

```powershell
powershell -ExecutionPolicy Bypass -File package.ps1
```

This puts `yt2md-windows-x64.zip` in `dist\`, with the same parts as the Mac app
(listed in `packaging/tools-windows.txt`) and Microsoft's C++ runtime. It isn't
signed, so Windows warns people who open it.

You don't need a Windows PC to build it. `.github/workflows/windows.yml` does it on
GitHub when the app or engine changes on `main` or `feat/windows`. It then runs the
engine check from a folder with a space and an accent in its name, opens the app and
takes pictures. The zip and the pictures are at the bottom of the run's page:

```bash
gh run list --workflow windows.yml
```

## Release it

1. Raise the version in `../pyproject.toml` and `Cargo.toml` (and both lock files).
2. Build and check the Mac app, push, and wait for the Windows workflow to pass.
3. Put `yt2md.dmg` and the workflow's `yt2md-windows-x64.zip` on a GitHub release,
   with their SHA-256 checksums and a link to `packaging/THIRD-PARTY.md`.
4. Keep those two file names, and don't mark the release as a pre-release. The
   download links in `../README.md` point at `releases/latest/download/<name>`,
   which GitHub answers only from the newest full release.

## Move to a newer Rune

Every Rune crate in `Cargo.toml` must use the same commit, and so must
`.tools/bin/rune`. Change them together, on purpose, then:

1. Run everything under *Check it*.
2. Open a digest, select text across two paragraphs, play a recording and
   press a timestamp.
3. Minimise the window, restore it, and press something.

## Known limits

- Mac: Apple silicon and macOS 14 or later only.
- Windows: 64-bit Intel or AMD only. It has passed the checks on GitHub's machines, but
  nobody has used it by hand on an ordinary PC yet.
- macOS can't play WebM. The reader offers to make a playable copy, for free.
- Budget limits are shown, not edited: change them in `settings.json`.
- There are no automatic updates.
