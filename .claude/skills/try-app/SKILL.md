---
name: try-app
description: Open the desktop app without a window, press things as a user would, and read what the screen then shows. Use after changing anything under desktop/src, or an engine route the app calls, before saying the change works. Free; about a second a run once built.
---

# try-app

A change to the app is not done until you have seen it on the screen. `cargo test` and the
engine check don't open a screen; this does.

## How

1. Find the row for what you changed in `desktop/FEATURES.md`. It names the scene to open,
   the steps to press and what should be there afterwards.
2. Run it from the repo root:

   ```bash
   python3 tests/try_app.py reader click:save --expect "Unsave"
   ```

   It rebuilds the app when `desktop/src` is newer than the binary (a minute or two), opens
   the scene on a copy of a small sample library with no AI keys, does the steps, and prints
   every element on the screen: its kind, its words and its `[name]`.
3. Read the listing. `--expect TEXT` and `--absent TEXT` turn it into pass or fail
   (exit 1 when the screen disagrees, 2 when a step couldn't be done). The picture is at
   `desktop/target/try-app/<scene>.png`; read it when the change is about how something
   looks, not what it says.
4. In your report, show the command and the lines that prove it. If you couldn't check
   something this way, say so; don't say it works.

`python3 tests/try_app.py --list` names every scene. Steps are `click:NAME`, `tap:NAME`
(put the cursor in a box), `type:TEXT`, `key:Enter` and `wait:SECS`; a NAME is whatever the
listing shows in square brackets.

## When you add or change a screen

Add or fix its row in `desktop/FEATURES.md` in the same change, and run the row. Write
"Works when" from what the listing printed, not from what the code should do.
`python3 tests/check_rules.py` fails when a row names a scene or element that is gone, or a
screen in `Route` is missing from the file.

## What it can't see

- Anything that needs real time to pass: a digest finishing, a download's progress, the
  scheduler. Time in a scene is made up.
- The file picker, video and audio playback, notifications, the Dock or tray.
- Anything that calls an AI: the sample library has no keys, so it answers "needs a key".
- The packaged app and Windows. Those are checked by `tests/check_engine.py desktop/dist/yt2md.app`
  and by the Windows workflow.

For those, say plainly that it was not checked on screen.
