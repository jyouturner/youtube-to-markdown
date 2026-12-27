#!/usr/bin/env python3
"""House rules for youtube_to_markdown.py that a program can check, and, when
run without a file, whether desktop/FEATURES.md still matches the app.

Each rule here used to be a sentence in CLAUDE.md. Free and instant: it only
reads the source, it runs nothing.

    python3 tests/check_rules.py [file.py]

Exit code 0 when every rule holds, 1 when one doesn't. The edit hook
(.claude/hooks/check-py-syntax.py) and tests/check_engine.py both run it.

A line that has a good reason to break a rule says so on that line:
    ...  # rule-ok: <rule name>, <why>
"""
import ast
import re
import sys
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "youtube_to_markdown.py"

# Where the one thing a rule forbids elsewhere is supposed to live.
WHICH_OK = {
    "_tool_candidates",               # find_tool's own search of PATH
    "_ensure_js_runtime_available",   # checks what yt-dlp itself will find on PATH
    "_tts_system",                    # macOS `say`, a system program, not a bundled tool
    "cmd_doctor",                     # reports what is on PATH
}
TOOLS = {"ffmpeg", "ffprobe", "yt-dlp", "deno", "node", "yt2md"}
OLD_NAMES = re.compile(r"^(slides\.pptx|(digest|panel|takeaway)\.mp3)$")


def _scopes(tree):
    """Map every node to the names of the functions and classes around it."""
    where = {}

    def walk(node, stack):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            stack = stack + (node.name,)
        where[node] = stack
        for child in ast.iter_child_nodes(node):
            walk(child, stack)

    walk(tree, ())
    return where


def _dotted(node):
    parts = []
    while isinstance(node, ast.Attribute):
        parts.append(node.attr)
        node = node.value
    if isinstance(node, ast.Name):
        parts.append(node.id)
    return ".".join(reversed(parts))


def _strings(node):
    """The literal text in a string or f-string."""
    if isinstance(node, ast.Constant) and isinstance(node.value, str):
        return [node.value]
    if isinstance(node, ast.JoinedStr):
        return [v.value for v in node.values
                if isinstance(v, ast.Constant) and isinstance(v.value, str)]
    return []


def _docstrings(tree):
    out = set()
    for node in ast.walk(tree):
        if isinstance(node, (ast.Module, ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            body = node.body
            if body and isinstance(body[0], ast.Expr) and isinstance(body[0].value, ast.Constant):
                out.add(body[0].value)
    return out


def check(source: str, filename: str = "youtube_to_markdown.py"):
    """Return a list of (line, rule, message). Empty when all is well."""
    tree = ast.parse(source, filename=filename)
    lines = source.splitlines()
    where = _scopes(tree)
    docs = _docstrings(tree)
    found = []

    def bad(node, rule, message):
        first, last = node.lineno, getattr(node, "end_lineno", node.lineno)
        if any(f"rule-ok: {rule}" in lines[i - 1] for i in range(first, last + 1)):
            return
        found.append((first, rule, message))

    for node in ast.walk(tree):
        scope = where.get(node, ())

        if isinstance(node, ast.Call):
            name = _dotted(node.func)

            if name == "shutil.which" and not (set(scope) & WHICH_OK):
                bad(node, "find-tool",
                    "shutil.which() here. A double-clicked app has almost no PATH: "
                    "use find_tool(name) or tool_path(name).")

            if name == "anthropic.Anthropic" and "AnthropicAPIBackend" not in scope:
                bad(node, "backend",
                    "anthropic.Anthropic(...) outside AnthropicAPIBackend. Take an optional "
                    "backend= and default to select_backend().")

            if name.endswith("Popen"):
                detached = any(
                    kw.arg is None and any(isinstance(n, ast.Name) and n.id == "_DETACH_KWARGS"
                                           for n in ast.walk(kw.value))
                    for kw in node.keywords)
                # A child whose output the caller reads line by line is waited
                # on, not left in the background, so it stays attached.
                waited = any(kw.arg == "stdout" and _dotted(kw.value).endswith("PIPE")
                             for kw in node.keywords)
                if not detached and not waited:
                    bad(node, "detach",
                        "background Popen without **_DETACH_KWARGS: on Windows a console "
                        "window pops up.")

            for kw in node.keywords:
                if kw.arg == "cache" and isinstance(kw.value, ast.Constant) and kw.value.value is True:
                    bad(node, "cache",
                        "cache=True. A cache write costs 1.25x and is a loss unless something "
                        "reads it within 5 minutes. Say who reads it, on this line.")

        # ["ffmpeg", ...] instead of [tool_path("ffmpeg"), ...]
        if isinstance(node, ast.List) and node.elts:
            head = node.elts[0]
            if isinstance(head, ast.Constant) and head.value in TOOLS and len(node.elts) > 1:
                bad(node, "find-tool",
                    f'a command that starts with the bare name "{head.value}". '
                    f'Use tool_path("{head.value}") or *find_tool("{head.value}").')

        if node in docs:
            continue
        for text in _strings(node):
            if "watch?v=" in text and "video_url_for" not in scope:
                bad(node, "video-url",
                    "a YouTube link built by hand. A local recording's ID is not a YouTube ID: "
                    "use video_url_for(id, meta) or timestamp_link_url().")
            if OLD_NAMES.match(text) and not (set(scope) & {"made_file", "_keep_made_file"}):
                bad(node, "made-file",
                    f'the fixed name "{text}". Decks and audio are named after the video: '
                    "find one with made_file(dir, kind), finish one with _keep_made_file().")

    found += _subcommands(tree)
    found += _stages(tree)
    return sorted(set(found))


def _subcommands(tree):
    """Every `sub.add_parser("x")` must also be in _main()'s list of names,
    or `yt2md x` is taken for a video file to digest."""
    declared = {}
    for node in ast.walk(tree):
        if (isinstance(node, ast.Call) and _dotted(node.func) == "sub.add_parser"
                and node.args and isinstance(node.args[0], ast.Constant)):
            declared[node.args[0].value] = node.lineno
    listed = set()
    for fn in ast.walk(tree):
        if isinstance(fn, ast.FunctionDef) and fn.name == "_main":
            for node in ast.walk(fn):
                if isinstance(node, ast.Compare) and isinstance(node.ops[0], ast.In) \
                        and isinstance(node.comparators[0], ast.Tuple):
                    listed |= {e.value for e in node.comparators[0].elts
                               if isinstance(e, ast.Constant)}
    if not declared or not listed:
        return [(1, "subcommand", "couldn't find the subcommands or _main()'s list of them; "
                                  "update tests/check_rules.py")]
    return [(line, "subcommand",
             f'subcommand "{name}" is missing from the list of names at the top of _main(), '
             "so `yt2md " + name + "` would be read as a video to digest.")
            for name, line in declared.items() if name not in listed]


def _stages(tree):
    """Every stage the job log can report needs a row in _STAGE_PROGRESS,
    or the library page fails with a KeyError while that stage runs."""
    markers, rows, line = None, None, 1
    for node in tree.body:
        target = None
        if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name):
            target = node.targets[0].id
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            target = node.target.id
        if target == "_ONEOFF_STAGE_MARKERS" and isinstance(node.value, ast.List):
            markers = [(e.elts[0].value, e.lineno) for e in node.value.elts
                       if isinstance(e, ast.Tuple) and isinstance(e.elts[0], ast.Constant)]
        if target == "_STAGE_PROGRESS" and isinstance(node.value, ast.Dict):
            rows = {k.value for k in node.value.keys if isinstance(k, ast.Constant)}
            line = node.lineno
    if not markers or not rows:
        return [(line, "stage", "couldn't find _ONEOFF_STAGE_MARKERS or _STAGE_PROGRESS; "
                                "update tests/check_rules.py")]
    return [(ln, "stage", f'stage "{name}" has no row in _STAGE_PROGRESS.')
            for name, ln in markers if name not in rows]


# One broken line per rule: the checker must catch each, or it has gone blind.
PLANTED = {
    "find-tool": ['import shutil\ndef f():\n    return shutil.which("ffmpeg")\n',
                  'def f():\n    return ["ffmpeg", "-i", "x"]\n'],
    "backend": ['def f():\n    return anthropic.Anthropic(api_key="k")\n'],
    "detach": ['def f():\n    return subprocess.Popen(["x"], stdin=subprocess.DEVNULL)\n'],
    "cache": ['def f(b):\n    return b.text("p", cache=True)\n'],
    "video-url": ['def f(i):\n    return f"https://www.youtube.com/watch?v={i}"\n'],
    "made-file": ['def f(d):\n    return d / "slides.pptx"\n'],
    "subcommand": ['def g(sub):\n    sub.add_parser("brand-new")\n'],
    "stage": ['_ONEOFF_STAGE_MARKERS = [("brand new", "x")]\n'],
}


def blind_spots(source: str):
    """Rules that miss their own planted example, added to the real file."""
    def count(text):
        seen = {}
        for _, rule, _ in check(text):
            seen[rule] = seen.get(rule, 0) + 1
        return seen

    planted = "".join("\n\n" + s for snippets in PLANTED.values() for s in snippets)
    before, after = count(source), count(source + planted)
    return [rule for rule, snippets in PLANTED.items()
            if after.get(rule, 0) - before.get(rule, 0) < len(snippets)]


# ---- the app's feature map (desktop/FEATURES.md) ---------------------------------

DESKTOP = SCRIPT.parent / "desktop"
FEATURE_MAP = DESKTOP / "FEATURES.md"
# Names the Rune kit gives its own parts; they are not written in desktop/src.
KIT_NAMES = re.compile(r"^(segment\d+|close|input)$")
_HOLE = re.compile(r"\{[^}]*\}|<[^>]*>")


def _same_name(asked: str, written: str) -> bool:
    """`digest-<id>` in the map and `digest-{}` in the source are the same name."""
    a, b = _HOLE.sub("\0", asked), _HOLE.sub("\0", written)
    if "\0" not in a and "\0" not in b:
        return a == b
    as_pattern = lambda t: re.compile(
        "".join(".+" if part == "\0" else re.escape(part)
                for part in re.split("(\0)", t)) + r"\Z")
    fill = lambda t: t.replace("\0", "x")
    return bool(as_pattern(b).match(fill(a)) or as_pattern(a).match(fill(b)))


def check_feature_map(map_text: str, scenes_rs: str, state_rs: str, all_rs: str):
    """The map can't name a scene, an element or a screen the app no longer has,
    and can't leave a screen out."""
    found = []
    scenes = set(re.findall(r'^\s*\("([a-z0-9-]+)",', scenes_rs, re.M))
    names = set(re.findall(r'"([A-Za-z0-9_{}:.-]+)"', all_rs))
    for number, line in enumerate(map_text.splitlines(), 1):
        cells = [c.strip() for c in line.split("|")]
        if not line.startswith("|") or len(cells) < 5 or set(cells[1]) <= set("-") \
                or cells[2] == "Scene":
            continue
        for scene in re.findall(r"`([^`]+)`", cells[2]):
            if scene not in scenes:
                found.append((number, "feature-map", f"no scene called {scene!r} in "
                              "desktop/src/scenes.rs; fix the row or drop it"))
        for name in re.findall(r"(?:click|tap):([^\s`,|]+)", cells[3]):
            if KIT_NAMES.match(name):
                continue
            if not any(_same_name(name, n) for n in names
                       if n[:1] == name[:1]):
                found.append((number, "feature-map", f"nothing in desktop/src is named "
                              f"{name!r}; the element was renamed or removed, so fix the row"))
    body = re.search(r"pub enum Route \{(.*?)\}", state_rs, re.S)
    for screen in re.findall(r"\b([A-Z]\w+)\b", body.group(1) if body else ""):
        if f"Route::{screen}" not in map_text:
            found.append((1, "feature-map", f"the screen Route::{screen} is not in "
                          "desktop/FEATURES.md; add its rows, or list it under 'Not mapped yet'"))
    return found


def feature_map_findings():
    if not FEATURE_MAP.exists():
        return []
    read = lambda p: p.read_text(encoding="utf-8")
    src = sorted((DESKTOP / "src").rglob("*.rs"))
    args = (read(DESKTOP / "src" / "scenes.rs"), read(DESKTOP / "src" / "state.rs"),
            "\n".join(read(p) for p in src))
    found = check_feature_map(read(FEATURE_MAP), *args)
    # A map that is wrong in three ways, to prove this still catches each.
    planted = ("| What | Scene | Steps | Works when |\n|---|---|---|---|\n"
               "| x | `no-such-scene` | `click:no-such-button` | y |\n")
    caught = " ".join(m for _, _, m in check_feature_map(planted, *args))
    for want in ("no-such-scene", "no-such-button", "Route::Library"):
        if want not in caught:
            found.append((1, "feature-map", "the checker no longer catches its own planted "
                          f"example ({want}); fix tests/check_rules.py"))
    return found


def main(argv):
    path = Path(argv[1]) if len(argv) > 1 else SCRIPT
    try:
        source = path.read_text(encoding="utf-8")
        found = check(source, str(path))
        if path.name == SCRIPT.name:
            found += [(1, rule, "the checker no longer catches its own planted example; "
                                "fix tests/check_rules.py") for rule in blind_spots(source)]
    except SyntaxError as e:
        print(f"{path}:{e.lineno}: syntax error: {e.msg}", file=sys.stderr)
        return 1
    for line, rule, message in found:
        print(f"{path.name}:{line}: [{rule}] {message}", file=sys.stderr)
    on_map = feature_map_findings() if len(argv) == 1 else []
    for line, rule, message in on_map:
        print(f"desktop/FEATURES.md:{line}: [{rule}] {message}", file=sys.stderr)
    found = found + on_map
    if found:
        print(f"{len(found)} rule(s) broken. See tests/check_rules.py.", file=sys.stderr)
        return 1
    print("rules ok")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
