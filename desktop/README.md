# yt2md for Mac

A native window onto the same `~/yt2md` library as the command line, the MCP
server and `yt2md serve`. It is written in Rust with
[Rune](https://github.com/anomalyco/rune), and starts the Python code as a
local engine.

```
yt2md.app ── starts ──> yt2md engine ──> ~/yt2md
 screens                 127.0.0.1, random port, new token each launch
```

**Where things go.** Digest, cost, budget and job logic lives in
`../youtube_to_markdown.py`. The code here only draws screens and sends
requests. If a screen needs a new number, add it to an engine route.

## Run it while developing

You need an Apple silicon Mac, `uv sync` done in the folder above, and the Rust
version in `rust-toolchain.toml`.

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
| `src/views/` | One file per screen |
| `src/scenes.rs` | Sample screens for pictures without opening a window |

## Check it

```bash
cargo test
uv run --project .. python ../tests/check_engine.py
target/debug/yt2md-desktop --list-scenes
target/debug/yt2md-desktop --snap reader.png --scene reader --settle --size 1120x780
```

The engine check uses a throwaway library and a stand-in for Claude, so it is
free. Scenes read whatever library `YT2MD_DATA` points at.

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
Developer ID, the result opens only on the Mac that built it. With an Apple
Developer membership:

```bash
APPLE_SIGN_IDENTITY="Developer ID Application: …" APPLE_NOTARY_PROFILE=… ./package.sh
```

The ffmpeg build is GPL version 3, so sharing the app means offering ffmpeg's
source too. See `packaging/THIRD-PARTY.md`.

## Move to a newer Rune

Every Rune crate in `Cargo.toml` must use the same commit, and so must
`.tools/bin/rune`. Change them together, on purpose, then:

1. Run everything under *Check it*.
2. Open a digest, select text across two paragraphs, play a recording and
   press a timestamp.
3. Minimise the window, restore it, and press something.

## Known limits

- Apple silicon and macOS 14 or later only.
- macOS can't play WebM. The reader offers to make a playable copy, for free.
- Budget limits are shown, not edited: change them in `settings.json`.
- Listening on a phone stays with `yt2md serve`.
- Installing Claude Code from the Setup page needs Node.js 20 or later.
- There are no automatic updates.
