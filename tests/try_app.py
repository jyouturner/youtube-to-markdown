#!/usr/bin/env python3
"""Open one screen of the desktop app without a window, press things, and say what it shows.

    python3 tests/try_app.py --list
    python3 tests/try_app.py library
    python3 tests/try_app.py library click:digest-local-8f2b14e64f click:mark-read --expect "Mark read"
    python3 tests/try_app.py library tap:search type:clip key:Enter

Free: a copy of the engine check's throwaway library, no AI keys, no window. Each run starts
from the same library, so what one run changes is gone in the next. It prints one line per
thing on the screen (kind, words, [name to press]) and saves a picture.

Steps, in order, after the scene's name:
    click:NAME   press the element with that name (the [name] in the listing)
    tap:NAME     the same, for putting the cursor in a text box
    type:TEXT    type into the box that has the cursor
    key:NAME     press a key (Enter, Escape, Tab, ...)
    wait:SECS    let that much time pass

--expect TEXT and --absent TEXT (repeatable) make it a check: exit 1 when the screen
disagrees. Exit 2 means the app or a step failed, for example a name that isn't there.

It drives the development build, on a made-up clock. Things that need real time to pass
(a digest running, a download) and things outside the window (the file picker, video
playback, notifications) are not covered. See desktop/FEATURES.md for what is on each screen.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DESKTOP = REPO / "desktop"
APP = DESKTOP / "target" / "debug" / ("yt2md-desktop.exe" if os.name == "nt" else "yt2md-desktop")
WORK = DESKTOP / "target" / "try-app"   # ignored by git, with the rest of target/
LIBRARY = WORK / "library"

SHOWN = 110          # characters of an element's words
STEP_GAP = 0.6       # seconds of made-up time between steps
SETTLE = 1.5         # and after the last one, before looking
TALL = 3200          # points; the height used when a step is below the bottom of the window


def fail(message, code=2):
    print(f"try_app: {message}", file=sys.stderr)
    sys.exit(code)


def build_if_stale(allow):
    sources = [*DESKTOP.glob("src/**/*.rs"), DESKTOP / "Cargo.toml", DESKTOP / "Cargo.lock", DESKTOP / "build.rs"]
    newest = max(p.stat().st_mtime for p in sources if p.exists())
    if APP.exists() and APP.stat().st_mtime >= newest:
        return
    if not allow:
        if not APP.exists():
            fail(f"no development build at {APP}; run without --no-build")
        print("try_app: the build is older than desktop/src; this shows the OLD app", file=sys.stderr)
        return
    print("try_app: building the app (desktop/src changed)...", file=sys.stderr)
    build = dict(args=["cargo", "build", "--locked"], cwd=DESKTOP, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    done = subprocess.run(**build)
    tools = "/Library/Developer/CommandLineTools"
    if done.returncode and sys.platform == "darwin" and "DEVELOPER_DIR" not in os.environ and os.path.isdir(tools):
        # Xcode's licence not accepted: the command line tools can link it (see desktop/README.md).
        done = subprocess.run(**build, env={**os.environ, "DEVELOPER_DIR": tools})
    if done.returncode:
        wrong = [line for line in done.stdout.splitlines() if line.startswith(("error", "warning: unused"))]
        fail("cargo build failed:\n  " + "\n  ".join(line[:300] for line in wrong[:20])
             + "\n  (run `cargo build --locked` in desktop/ for all of it)")


def make_library(fresh):
    """The engine check leaves its throwaway library behind when asked; keep one copy of it."""
    if LIBRARY.exists() and not fresh:
        return
    uv = shutil.which("uv")
    if not uv:
        fail("uv isn't on PATH; it is needed once, to make the sample library")
    print("try_app: making the sample library with the engine check (about a minute, free)...", file=sys.stderr)
    shutil.rmtree(LIBRARY, ignore_errors=True)
    WORK.mkdir(parents=True, exist_ok=True)
    done = subprocess.run([uv, "run", "python", str(REPO / "tests" / "check_engine.py")], cwd=REPO,
                          env={**os.environ, "YT2MD_KEEP_LIBRARY": str(LIBRARY)},
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if not LIBRARY.exists():
        fail("the engine check left no library:\n" + done.stdout[-2000:])


def safe_env(data):
    """No key reaches the engine, from the shell or from a .env file, so nothing can be spent."""
    env = {k: v for k, v in os.environ.items() if not k.endswith("_API_KEY")}
    for name in ("ANTHROPIC_API_KEY", "OPENAI_API_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY", "ANTHROPIC_ADMIN_KEY"):
        env[name] = ""
    env.update(YT2MD_DATA=str(data), PYTHON_DOTENV_DISABLED="1", RUNE_PERF_WARN="0")
    return env


def script_for(steps):
    """Rune's input script for our steps, and the made-up time to look at."""
    events, t = [], 0.3
    for step in steps:
        kind, _, what = step.partition(":")
        if kind in ("click", "tap") and what:
            events.append({"t": round(t, 2), "type": kind, "key": what})
        elif kind == "type" and what:
            events.append({"t": round(t, 2), "type": "type", "text": what, "every": 0.02})
            t += 0.02 * len(what)
        elif kind == "key" and what:
            events.append({"t": round(t, 2), "type": "key", "name": what})
        elif kind == "wait":
            try:
                t += float(what) - STEP_GAP
            except ValueError:
                fail(f"wait needs a number of seconds, not {what!r}")
        else:
            fail(f"don't know the step {step!r}; use click:NAME, tap:NAME, type:TEXT, key:NAME or wait:SECS")
        t += STEP_GAP
    return events, round(t - STEP_GAP + SETTLE, 2)


def lines_of(tree):
    """(kind, words, name, notes) for each thing on the screen that says something."""
    said, out = {}, []
    for e in tree.get("elements", []):
        words = e.get("label") or e.get("text") or ""
        said[e["path"]] = words
        if not words or e.get("opacity", 1) == 0:
            continue
        parent = e["path"].rsplit("/", 1)[0]
        if e["role"] in ("text", "icon") and said.get(parent) == words:
            continue  # a button's own caption
        notes = [n for n, on in (("has the cursor", e.get("focused")), ("selected", e.get("itemSelected")),
                                 ("off", e.get("inert"))) if on]
        out.append((e["role"], " ".join(str(words).split()), e.get("key") or "", notes))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], epilog="See the top of this file for the steps.")
    ap.add_argument("scene", nargs="?", help="a name from --list, for example library, reader, ideas-idea")
    ap.add_argument("steps", nargs="*", help="click:NAME tap:NAME type:TEXT key:NAME wait:SECS")
    ap.add_argument("--list", action="store_true", help="print the scenes and stop")
    ap.add_argument("--expect", action="append", default=[], metavar="TEXT", help="fail unless the screen shows this")
    ap.add_argument("--absent", action="append", default=[], metavar="TEXT", help="fail if the screen shows this")
    ap.add_argument("--png", type=Path, help="where to save the picture (default desktop/target/try-app/<scene>.png)")
    ap.add_argument("--size", default="1120x780", help="window size in points")
    ap.add_argument("--digest", help="the digest the reader scenes open (default: the first)")
    ap.add_argument("--no-build", action="store_true", help="don't rebuild a stale app; warn instead")
    ap.add_argument("--fresh-library", action="store_true", help="make the sample library again")
    args = ap.parse_intermixed_args()

    build_if_stale(not args.no_build)
    if args.list:
        return subprocess.run([str(APP), "--list-scenes"]).returncode
    if not args.scene:
        ap.error("name a scene, or use --list")
    make_library(args.fresh_library)
    events, at = script_for(args.steps)
    png = (args.png or WORK / f"{args.scene}.png").resolve()
    png.parent.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="try-app-") as tmp:
        tmp = Path(tmp)
        data = tmp / "library"
        (tmp / "steps.json").write_text(json.dumps(events))
        env = safe_env(data)
        if args.digest:
            env["YT2MD_SCENE_DIGEST"] = args.digest
        def run(size):
            cmd = [str(APP), "--scene", args.scene, "--settle", "--size", size, "--snap", str(png),
                   "--tree", str(tmp / "tree.json"), "--script", str(tmp / "steps.json"), "--at", str(at)]
            shutil.rmtree(data, ignore_errors=True)
            shutil.copytree(LIBRARY, data)
            (data / ".env").unlink(missing_ok=True)
            try:
                ran = subprocess.run(cmd, cwd=tmp, env=env, capture_output=True, text=True, timeout=120)
            except subprocess.TimeoutExpired:
                fail("the app didn't finish in two minutes")
            return ran, [line for line in ran.stderr.splitlines() if line.strip() and not line.startswith("rune: ")]

        ran, said = run(args.size)
        taller = ""
        if ran.returncode and any("is not shown" in line for line in said):
            # A step named something further down a long page. There is no scroll step, so give
            # the window room for the whole page and start again.
            taller = args.size.split("x")[0] + f"x{TALL}"
            ran, said = run(taller)
        if ran.returncode or not (tmp / "tree.json").exists():
            fail("the app stopped with exit code %d\n  %s" % (ran.returncode, "\n  ".join(said) or "(it said nothing)"))
        tree = json.loads((tmp / "tree.json").read_text())

    shown = lines_of(tree)
    print(f"{args.scene}" + "".join(f" > {s}" for s in args.steps)
          + (f"   (window made {taller}: a step was below the bottom)" if taller else ""))
    for kind, words, name, notes in shown:
        words = words if len(words) <= SHOWN else words[:SHOWN - 1] + "…"
        print(f"  {kind:<9} {words}" + (f"  [{name}]" if name else "") + "".join(f"  ({n})" for n in notes))
    for line in said:
        print(f"  app said: {line}")
    try:
        print(f"picture: {png.relative_to(REPO)}")
    except ValueError:
        print(f"picture: {png}")

    everything = "\n".join(words for _, words, _, _ in shown)
    wrong = [f'expected "{t}", and the screen doesn\'t show it' for t in args.expect if t not in everything]
    wrong += [f'the screen shows "{t}", and it shouldn\'t' for t in args.absent if t in everything]
    for w in wrong:
        print(f"FAIL  {w}", file=sys.stderr)
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
