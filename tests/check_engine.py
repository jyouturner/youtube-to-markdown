"""End-to-end check of `yt2md engine` and the job, lock and tool code under it.

    uv run python tests/check_engine.py
    uv run python tests/check_engine.py desktop/dist/yt2md.app   # the packaged engine
    uv run python tests/check_engine.py desktop\\dist\\yt2md       # the same on Windows

Free and self-contained: it builds a throwaway library with a short generated
clip, and answers every LLM call and every request for a provider's pricing page
from a stub server on this machine, so it
never reads ~/yt2md, never loads a .env and can't spend anything. Needs ffmpeg
(from YT2MD_TOOLS_DIR when that is set). Takes about a minute. YT2MD_KEEP_LIBRARY
names a folder to copy the library to at the end, such as for screenshots.
"""
import http.server
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
PYTHON, SCRIPT = sys.executable, REPO / "youtube_to_markdown.py"
WIN = sys.platform == "win32"
EXE = ".exe" if WIN else ""
BUNDLE = None
if len(sys.argv) > 1:
    BUNDLE = Path(sys.argv[1]).resolve() / ("engine" if WIN else "Contents/Resources/engine")
    PYTHON = str(BUNDLE / ("python/python.exe" if WIN else "python/bin/python3"))
    SCRIPT = BUNDLE / "youtube_to_markdown.py"
TOOLS = str(BUNDLE / "bin") if BUNDLE else os.environ.get("YT2MD_TOOLS_DIR")
failures = []


def check(name, ok, detail=""):
    print(("  ok    " if ok else "  FAIL  ") + name + (f"  [{detail}]" if not ok else ""),
          flush=True)
    if not ok:
        failures.append(name)


# ---- a stand-in for the Anthropic, OpenAI and Gemini APIs ----

def loose(schema):
    """Parts of a JSON schema that OpenAI's strict mode would refuse."""
    if isinstance(schema, list):
        return [x for s in schema for x in loose(s)]
    if not isinstance(schema, dict):
        return []
    out = [k for k in ("$ref", "$defs", "default") if k in schema]
    if "properties" in schema and (schema.get("additionalProperties") is not False
                                   or schema.get("required") != list(schema["properties"])):
        out.append("properties")
    return out + [x for v in schema.values() for x in loose(v)]


def google(model, into, out, cached):
    cells = "".join(f"<tr>\n<td>\n\n{name}\n\n</td>\n<td>\n\nFree of charge\n\n</td>\n"
                    f"<td>\n\n{price}\n\n</td>\n</tr>\n" for name, price in (
                        ("Input price", into), ("Output price (including thinking tokens)", out),
                        ("Context caching price", cached)))
    return (f"## {model} {{#{model}}}\n\n*[`{model}`](/docs/models/{model})*\n\nStandard\n\n"
            "<table>\n<tr>\n<th>\nFeature\n</th>\n<th>\nFree Tier\n</th>\n<th>\n"
            f"Paid Tier, per 1M tokens in USD\n</th>\n</tr>\n{cells}</table>\n\n")


# The providers' pricing pages, cut down to a few models.
PAGES = {
    "anthropic": """
| Model | Base input tokens | 5m cache writes | 1h cache writes | Cache hits and refreshes | Output tokens |
| --- | --- | --- | --- | --- | --- |
| Claude Opus 5.6 | $4 / MTok | $5 / MTok | $8 / MTok | $0.20 / MTok<sup>2</sup> | $20 / MTok |
| Claude Opus 5 | $5 / MTok | $6.25 / MTok | $10 / MTok | $0.50 / MTok | $25 / MTok |
| Claude Opus 4.7 | $5 / MTok | $6.25 / MTok | $10 / MTok | $0.50 / MTok | $25 / MTok |
| Claude Sonnet 4.6 | $3 / MTok | $3.75 / MTok | $6 / MTok | $0.30 / MTok | $15 / MTok |
| Claude Haiku 4.5 | $1 / MTok | $1.25 / MTok | $2 / MTok | $0.10 / MTok | $5 / MTok |

| Model | Batch input | Batch output |
| --- | --- | --- |
| Claude Sonnet 4.6 | $1.50 / MTok | $7.50 / MTok |
""",
    "openai": """
Above 272,000 input tokens, Long rates apply.

### Standard pricing data

| Model | Short context input | Short context output | Short context cached input | Short context 30m write | Long context input | Long context output | Long context cached input | Long context 30m write |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| gpt-6.3-astra | $8.00 | $40.00 | $0.40 | $10.00 | $16.00 | $60.00 | $0.80 | $20.00 |
| gpt-6.2-sol | $2.00 | $10.00 | $0.10 | $2.50 | $4.00 | $15.00 | $0.20 | $5.00 |
| gpt-6-luna | $0.10 | $0.50 | $0.01 | $0.125 | $0.20 | $0.75 | $0.02 | $0.25 |

### Batch pricing data

| Model | Input | Output |
| --- | --- | --- |
| gpt-6.2-sol | $1.00 | $5.00 |
""",
    "gemini": google("gemini-helium", "$1.50", "$7.50", "$0.075")
    + google("gemini-4-carbon", "$4.00", "$20.00", "$0.20")
    + google("gemini-3.5-flash-lite", "$0.30", "$2.50", "$0.03")
    + google("gemini-3.6-flash", *(
        f"${a} through December 31, 2098.   \n${b} starting January 1, 2099."
        for a, b in (("0.75", "1.50"), ("3.75", "7.50"), ("0.075", "0.15")))),
}


class Stub(http.server.BaseHTTPRequestHandler):
    delay = 0.0
    calls = 0
    seen = []      # (provider, model, has an image) of OpenAI and Gemini calls
    problems = []  # what the real APIs would have refused

    def log_message(self, *a):
        pass

    def reply(self, body, status=200):
        out = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        try:
            self.wfile.write(out)
        except OSError:
            pass

    def do_GET(self):
        """The pricing pages, and the model lists, which is how a key is checked."""
        if self.path.startswith("/prices/"):
            out = PAGES[self.path.split("/")[-1]].encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(out)))
            self.end_headers()
            return self.wfile.write(out)
        key = (self.headers.get("x-api-key") or self.headers.get("x-goog-api-key")
               or self.headers.get("Authorization") or "")
        if "good" in key:
            return self.reply({"data": [], "models": [], "has_more": False})
        if "v1beta" in self.path:
            return self.reply({"error": {"code": 400, "message": "API key not valid."}}, 400)
        self.reply({"type": "error", "error": {
            "type": "authentication_error", "message": f"Incorrect key {key}"}}, 401)

    def do_POST(self):
        req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        Stub.calls += 1
        time.sleep(Stub.delay)
        blob = json.dumps(req)
        if '"start_time": {' in blob:  # the digest's answer format
            text = json.dumps({"title": "Stub clip", "overview": "An overview.", "topics": [
                {"title": "First part", "start_time": 0.0, "summary": "It starts.",
                 "key_points": ["One", "Two"]},
                {"title": "Second part", "start_time": 6.0, "summary": "It goes on.",
                 "key_points": ["Three"]}]})
        elif "candidate_index" in blob:
            text = json.dumps({"choices": [
                {"topic_index": i, "candidate_index": 0, "rationale": "x"} for i in (0, 1)]})
        elif "is_new" in blob:
            text = json.dumps({"tags": [{"tag": "stub-topic", "is_new": True}], "reason": ""})
        elif "Sources:" in blob and "Question:" in blob:
            text = "It goes on [1], as the speaker says [2, 1]. Nothing backs this [99]."
        else:
            text = "Stub prose about the clip, see [0:06](/x/media.mp4#t=6)."
        if "responses" in self.path:
            form = (req.get("text") or {}).get("format") or {}
            Stub.seen.append(("openai", req["model"], "input_image" in blob))
            Stub.problems += loose(form.get("schema"))
            return self.reply({"status": "completed", "output": [
                {"type": "reasoning", "summary": []},
                {"type": "message", "content": [{"type": "output_text", "text": text}]}],
                "usage": {"input_tokens": 1000, "output_tokens": 500,
                          "input_tokens_details": {"cached_tokens": 400}}})
        if "v1beta" in self.path:
            Stub.seen.append(("gemini", self.path.split("/")[-1].split(":")[0],
                              "inlineData" in blob))
            Stub.problems += loose(req["generationConfig"].get("responseJsonSchema"))
            return self.reply({"candidates": [{"finishReason": "STOP", "content": {"parts": [
                {"text": "thinking aloud", "thought": True}, {"text": text}]}}],
                "usageMetadata": {"promptTokenCount": 1000, "cachedContentTokenCount": 400,
                                  "candidatesTokenCount": 200, "thoughtsTokenCount": 300}})
        self.reply({
            "id": "msg_1", "type": "message", "role": "assistant", "model": req["model"],
            "content": [{"type": "text", "text": text}], "stop_reason": "end_turn",
            "stop_sequence": None, "usage": {"input_tokens": 100, "output_tokens": 50}})


stub = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Stub)
threading.Thread(target=stub.serve_forever, daemon=True).start()


# ---- the engine under test ----

class Engine:
    def __init__(self, env, *flags):
        self.proc = subprocess.Popen(
            [PYTHON, str(SCRIPT), "engine", "--exit-with-parent", *flags],
            cwd=tmp, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=open(tmp / "engine.log", "a"), text=True, encoding="utf-8")
        self.hello = json.loads(self.proc.stdout.readline())

    def call(self, path, body=None, *, token=None, host=None):
        """(status, json) for a GET, or a POST when there's a body."""
        req = urllib.request.Request(
            f"http://127.0.0.1:{self.hello['port']}{path}",
            data=None if body is None else json.dumps(body).encode(),
            headers={"Authorization": f"Bearer {token or self.hello['token']}",
                     "Content-Type": "application/json",
                     **({"Host": host} if host else {})})
        try:
            with urllib.request.urlopen(req, timeout=40) as r:
                return r.status, json.load(r)
        except urllib.error.HTTPError as e:
            answer = json.load(e)
            if e.code >= 500:
                print(f"  engine error on {path}: {answer}", flush=True)
            return e.code, answer

    def wait_job(self, job, timeout=60):
        deadline = time.time() + timeout
        while time.time() < deadline:
            row = self.call(f"/jobs/{job}")[1]
            if row["phase"] != "running":
                return row
            time.sleep(0.2)
        raise TimeoutError(f"job {job}")

    def close(self):
        """Closing stdin is how the app says goodbye."""
        self.proc.stdin.close()
        return self.proc.wait(10)


def alive(pid):
    if WIN:
        out = subprocess.run(["tasklist", "/NH", "/FI", f"PID eq {pid}"], capture_output=True, text=True)
        return str(pid) in out.stdout
    out = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)],
                         capture_output=True, text=True).stdout.strip()
    return bool(out) and not out.startswith("Z")


def kill_tree(pid):
    if WIN:
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
    else:
        os.killpg(pid, signal.SIGKILL)


def listening(e):
    """The addresses the engine accepts connections on."""
    if WIN:
        out = subprocess.run(["netstat", "-ano", "-p", "TCP"], capture_output=True, text=True).stdout
        return [x.split()[1] for x in out.splitlines()
                if "LISTENING" in x and x.split()[1].endswith(f":{e.hello['port']}")]
    out = subprocess.run(["lsof", "-nP", "-a", "-p", str(e.proc.pid), "-iTCP", "-sTCP:LISTEN", "-Fn"],
                         capture_output=True, text=True, env={"PATH": "/usr/sbin:/usr/bin"}).stdout
    return [x[1:] for x in out.splitlines() if x.startswith("n")]


tmp = Path(tempfile.mkdtemp(prefix="yt2md-check-")).resolve()
data = tmp / "library"
rec = tmp / "recordings"
rec.mkdir()
data.mkdir()
ffmpeg = (str(Path(TOOLS) / f"ffmpeg{EXE}") if TOOLS
          else shutil.which("ffmpeg") or "/opt/homebrew/bin/ffmpeg")
for n, name in enumerate(("clip one", "clip two", "clip three", "openai", "gemini")):
    subprocess.run(
        [ffmpeg, "-v", "error", "-f", "lavfi", "-i",
         f"testsrc=duration={12 + n}:size=640x360:rate=10", "-f", "lavfi", "-i",
         f"sine=duration={12 + n}", "-shortest", "-pix_fmt", "yuv420p",
         str(rec / f"{name}.mp4")], check=True)
# Too short for interval frames, and in a format macOS can't play.
subprocess.run(
    [ffmpeg, "-v", "error", "-f", "lavfi", "-i", "testsrc=duration=7:size=320x180:rate=10",
     "-f", "lavfi", "-i", "sine=duration=7", "-shortest", "-c:v", "libvpx-vp9", "-deadline",
     "realtime", "-cpu-used", "8", "-c:a", "libopus", str(rec / "short.webm")], check=True)
(rec / "notes.txt").write_text("not a recording")
# "api" is what Anthropic was called before there were other providers.
(data / "settings.json").write_text(json.dumps({"llm_backend": "api", "tts_provider": "macos"}))

# As bare as the environment a double-clicked app gets.
if WIN:
    root = os.environ["SystemRoot"]
    env = {k: os.environ[k] for k in (
        "SystemRoot", "SystemDrive", "ComSpec", "USERPROFILE", "LOCALAPPDATA", "APPDATA",
        "ProgramData", "ProgramFiles", "NUMBER_OF_PROCESSORS") if k in os.environ}
    env.update(PATH=f"{root}\\System32;{root}", TEMP=str(tmp), TMP=str(tmp), PYTHONUTF8="1")
else:
    env = {"HOME": os.environ["HOME"], "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "TMPDIR": str(tmp)}
env.update({
    "YT2MD_DATA": str(data),
    "PYTHON_DOTENV_DISABLED": "1", "ANTHROPIC_ADMIN_KEY": "",
    "ANTHROPIC_API_KEY": "sk-ant-stub-key-for-checks-0000",
    "ANTHROPIC_BASE_URL": f"http://127.0.0.1:{stub.server_port}",
    "OPENAI_BASE_URL": f"http://127.0.0.1:{stub.server_port}/v1",
    "GEMINI_BASE_URL": f"http://127.0.0.1:{stub.server_port}/v1beta",
    "YT2MD_PRICES_BASE": f"http://127.0.0.1:{stub.server_port}/prices",
})
if TOOLS:
    env["YT2MD_TOOLS_DIR"] = TOOLS
if BUNDLE:
    env.update(PYTHONDONTWRITEBYTECODE="1", PYTHONNOUSERSITE="1")
SRT = "".join(
    f"{i+1}\n00:00:{i*3:02d},000 --> 00:00:{i*3+3:02d},000\nspoken words number {i}\n\n"
    for i in range(4))


def give_transcript(video_id):
    """So no check waits for, or downloads, a Whisper model."""
    d = data / "digests" / video_id / "downloads" / video_id
    d.mkdir(parents=True, exist_ok=True)
    (d / f"{video_id}.en.srt").write_text(SRT)


engines = []
try:
    print("Access")
    e = Engine(env)
    engines.append(e)
    check("says where its library is", e.hello["data_dir"] == str(data), e.hello)
    check("answers with the token", e.call("/health")[0] == 200)
    check("refuses a wrong token", e.call("/health", token="nope")[0] == 401)
    check("refuses another host name", e.call("/health", host="evil.example")[0] == 401)
    addrs = listening(e)
    check("listens on this computer only", addrs == [f"127.0.0.1:{e.hello['port']}"], addrs)

    check("serves no website", e.call("/")[0] == 404)
    for gone in ("serve", "mcp"):
        r = subprocess.run([PYTHON, str(SCRIPT), gone], env=env, capture_output=True, text=True,
                           stdin=subprocess.DEVNULL, timeout=60)
        check(f"yt2md {gone} says it's gone", r.returncode == 1 and "has been removed" in r.stderr,
              r.stderr[-300:])

    print("Finding programs without PATH")
    tools = e.call("/setup")[1]["tools"]
    check("ffmpeg and ffprobe found", all(t["path"] for t in tools[:2]), tools)
    if BUNDLE:
        check("and they are the app's own",
              # As paths, because Windows may answer ffmpeg.EXE.
              {BUNDLE / "bin" / f"{n}{EXE}" for n in ("ffmpeg", "ffprobe", "deno")}
              <= {Path(t["path"]) for t in tools if t["path"]}, tools)

    print("Adding a recording")
    one = str(rec / "clip one.mp4")
    code, est = e.call("/estimate", {"path": one})
    check("estimates before spending", code == 200 and est["est_usd"] > 0 and not est["exists"], est)
    check("estimate stages nothing", not (data / "digests" / est["video_id"]).exists())
    check("no model was called", Stub.calls == 0)
    check("not a recording", e.call("/estimate", {"path": str(rec / "notes.txt")})[0] == 400)
    check("not a YouTube link", e.call("/estimate", {"url": "https://example.com/x"})[0] == 400)
    check("needs confirming", e.call("/digest", {"path": one})[0] == 400)
    usual = e.call("/estimate")[1]
    check("says what a video usually costs", 0 < usual["est_usd"] < usual["ask_above_usd"], usual)
    check("a quick start still needs a YouTube link",
          e.call("/digest", {"url": "https://example.com/x", "quick": True})[0] == 400)
    check("and is for links only", e.call("/digest", {"path": one, "quick": True})[0] == 400)
    vid = est["video_id"]
    give_transcript(vid)
    rev = e.call("/status")[1]["rev"]
    t0 = time.time()
    code, started = e.call("/digest", {"path": one, "confirm": True})
    check("starts a job", started.get("status") == "started", started)
    check("a second click doesn't start another",
          e.call("/digest", {"path": one, "confirm": True})[1]["status"] == "already_running")
    snap = e.call(f"/status?rev={rev}&wait=20")[1]
    check("long poll wakes on change", snap["rev"] != rev and time.time() - t0 < 15)
    done = e.wait_job(started["job"])
    check("a running job says how far it is",
          all(1 <= j["step"] <= j["steps"] and j["doing"] if j["phase"] == "running"
              else j["step"] == 0 for j in snap["jobs"]) and snap["jobs"], snap["jobs"])
    check("digest finishes", done["phase"] == "done", done.get("error") or done)
    items = e.call("/library")[1]["digests"]
    check("shows in the library", [i["id"] for i in items] == [vid], items)

    print("Reading")
    d = e.call(f"/digests/{vid}")[1]
    md = d["documents"].get("digest", "")
    check("digest, panel and takeaway", set(d["documents"]) == {"digest", "panel", "takeaway"},
          list(d["documents"]))
    check("no HTML left in documents", not re.search(r"<\w+", "".join(d["documents"].values())), md)
    check("timestamps are seek links", "](yt2md:seek/6)" in md, md)
    images = re.findall(r"!\[[^\]]*\]\(([^)]+)\)", md)
    check("images exist", images and all((Path(d["base_dir"]) / i).exists() for i in images), images)
    check("media exists", Path(d["media_path"] or "/none").exists())
    check("transcript", "number 3" in e.call(f"/digests/{vid}/transcript")[1]["blocks"][0]["text"])
    check("search finds the transcript", e.call("/search?q=spoken")[1]["hits"] != [])
    check("topics", [t["topic"] for t in e.call("/topics")[1]["topics"]] == ["stub-topic"],
          e.call("/topics"))
    code, made = e.call(f"/digests/{vid}/markdown", {"parts": ["transcript", "digest"]})
    text = made.get("markdown", "")
    check("chosen parts as one Markdown text", made.get("parts") == ["digest", "transcript"]
          and text.startswith(f"# {d['title']}\n") and "\n## Digest\n" in text
          and "\n## Transcript\n\n[0:00] " in text and "## Panel" not in text, made)
    check("with nothing only the app can read", not re.search(
        r"<\w+|!\[|yt2md:|/digests/", text), text)
    out = data / "saved here.md"
    code, saved = e.call(f"/digests/{vid}/markdown", {"parts": ["digest", "transcript"], "path": str(out)})
    check("saved as a file", code == 200 and out.read_text(encoding="utf-8") == text
          and not list(data.glob(".saved*")), saved)
    check("each part's length", set(d["words"]) == {"digest", "panel", "takeaway", "transcript"}
          and all(d["words"].values()), d["words"])
    check("no parts, no file", e.call(f"/digests/{vid}/markdown", {"parts": []})[0] == 400
          and e.call(f"/digests/{vid}/markdown", {"parts": ["../x"]})[0] == 400)
    check("unknown ID", e.call("/digests/nothere")[0] == 404
          and e.call("/digests/nothere/markdown", {"parts": ["digest"]})[0] == 404)
    check("path in an ID", e.call("/digests/..%2F..%2Fetc")[0] == 404)
    e.call(f"/digests/{vid}/flags", {"read": True, "saved": True})
    row = e.call("/library?saved=1")[1]["digests"][0]
    check("read and saved stick", row["read"] and row["user_saved"])
    e.call(f"/digests/{vid}/tags", {"add": ["my-tag"]})
    check("user tag", len(e.call("/library?topic=my-tag")[1]["digests"]) == 1)
    before = Stub.calls
    code, got = e.call("/ask", {"question": "What is spoken about the clip?"})
    check("a question gets an answer with its sources", code == 200 and got["status"] == "ok"
          and [p["n"] for p in got["sources"]] == [1, 2] and got["sources"][0]["digest_id"] == vid
          and Stub.calls == before + 1, got)
    check("each citation is a link for the app", "[[1]](yt2md:source/1)" in got["markdown"]
          and "[[2]](yt2md:source/2)[[1]](yt2md:source/1)" in got["markdown"]
          and "[99]" in got["markdown"] and "source/99" not in got["markdown"], got["markdown"])
    check("the answer's cost is recorded", got["cost_usd"] > 0 and any(
        json.loads(x)["kind"] == "ask" for x in (data / "logs/llm_usage.jsonl").read_text().splitlines()), got)
    before = Stub.calls
    code, got = e.call("/ask", {"question": "zymurgy of quasars?"})
    check("a question the library can't answer is free", code == 200 and got["status"] == "nothing"
          and Stub.calls == before, got)
    check("no question, no answer", e.call("/ask", {"question": "  "})[0] == 400)
    costs = e.call("/activity")[1]
    check("costs recorded", costs["windows"][0]["usd"] > 0 and costs["runs"][0]["success"], costs)
    check("runs carry a date", costs["runs"][0]["day"] == time.strftime("%Y-%m-%d"), costs["runs"][0])

    print("Jobs that fail, stop, retry and outlive the engine")
    Stub.delay = 4.0
    two = str(rec / "clip two.mp4")
    vid2 = e.call("/estimate", {"path": two})[1]["video_id"]
    give_transcript(vid2)
    j2 = e.call("/digest", {"path": two, "confirm": True})[1]
    time.sleep(1.5)
    check("cancel", e.call(f"/jobs/{j2['job']}/cancel", {})[1].get("status") == "cancelled")
    time.sleep(0.5)
    check("its process is gone", not alive(j2["job_id"]))
    again = e.call(f"/jobs/{j2['job']}/retry", {})[1]
    check("retry starts a new job", again.get("status") == "started", again)
    log = Path(e.call(f"/jobs/{j2['job']}")[1]["log_path"])
    key = "sk-ant-" + "x" * 20
    with log.open("a", encoding="utf-8") as fh:
        fh.write(f"\n{key} {Path.home()}/private https://r1.googlevideo.com/v?ip=1.2.3.4\n")
    report = e.call(f"/jobs/{j2['job']}/report?app=9.9")[1]["report"]
    check("error report has the details", all(
        t in report for t in ("App: 9.9", "yt-dlp 20", "Cancelled", "~/private")), report)
    check("and nothing private", not any(
        t.lower() in report.lower() for t in (key, str(Path.home()) + os.sep, "1.2.3.4")), report)
    check("no report for an unknown job", e.call("/jobs/9999/report")[0] == 404)
    check("engine leaves with its parent", e.close() == 0)
    e = Engine(env)
    engines.append(e)
    snap = e.call("/status")[1]
    row = next(j for j in snap["jobs"] if j["id"] == again["job"])
    # A slow machine can take half a minute to start the engine again, and by then the
    # job has finished. Finished well is the same proof: it couldn't have ended in the
    # second before the first engine left, with every AI answer taking four.
    check("job outlived the engine", row["phase"] == "running"
          or (row["phase"] == "done" and row["exit_code"] == 0), row)
    Stub.delay = 0.0
    done = e.wait_job(again["job"])
    check("and its result is recorded", done["phase"] == "done" and done["exit_code"] == 0, done)
    Stub.delay = 6.0
    three = str(rec / "clip three.mp4")
    vid3 = e.call("/estimate", {"path": three})[1]["video_id"]
    give_transcript(vid3)
    j3 = e.call("/digest", {"path": three, "confirm": True})[1]
    time.sleep(1.5)
    kill_tree(j3["job_id"])
    check("a killed job is noticed", e.wait_job(j3["job"])["phase"] == "error")
    Stub.delay = 0.0
    code, audio = e.call(f"/digests/{vid}/generate", {"kind": "audio_takeaway"})
    done = e.wait_job(audio["job"]) if audio.get("job") else audio
    check("free audio job", done.get("phase") == "done", done)
    d = e.call(f"/digests/{vid}")[1]
    spoken = Path(d["audio_paths"].get("takeaway", "/none"))
    check("audio is named after the video", spoken.is_file()
          and spoken.name == f"{d['title']} - takeaway.mp3", d["audio_paths"])
    check("and nothing half-made is left", not list(spoken.parent.glob("making-*")))
    (spoken.parent / "slides.pptx").write_bytes(b"old")
    deck = Path(e.call(f"/digests/{vid}")[1]["slides_path"] or "/none")
    check("a deck from an older version gets a name too", deck.is_file()
          and deck.name == f"{d['title']} - slides.pptx"
          and not (deck.parent / "slides.pptx").exists(), deck)
    row = e.call(f"/digests/{vid}")[1]
    check("and the library still finds both", row["has_slides"] and row["has_audio"]["takeaway"], row)
    deck.unlink()

    print("Short clips, playable copies, hidden digests")
    short = str(rec / "short.webm")
    vid4 = e.call("/estimate", {"path": short})[1]["video_id"]
    give_transcript(vid4)
    done = e.wait_job(e.call("/digest", {"path": short, "confirm": True})[1]["job"])
    check("a 7-second clip is digested", done["phase"] == "done", done.get("error"))
    d = e.call(f"/digests/{vid4}")[1]
    check("the original is offered first", not d["media_is_copy"] and d["media_has_picture"], d)
    made = e.call(f"/digests/{vid4}/generate", {"kind": "playback"})[1]
    done = e.wait_job(made["job"]) if made.get("job") else made
    d = e.call(f"/digests/{vid4}")[1]
    check("a playable copy replaces it", d["media_is_copy"]
          and Path(d["media_path"]).name == "playback.mp4", (done, d.get("media_path")))
    shown = re.findall(r"!\[[^\]]*\]\(([^)]*)\)", d["documents"]["digest"])
    check("every picture comes with its size",
          shown and all(min(d["picture_sizes"].get(p, [0])) > 0 for p in shown),
          (shown, d["picture_sizes"]))
    pictures = list((data / "digests" / vid4).rglob("*.jpg"))
    for f in pictures:
        f.unlink()
    check("missing pictures are left out",
          pictures and "![" not in e.call(f"/digests/{vid4}")[1]["documents"]["digest"], pictures)
    before = e.call("/status")[1]["total"]
    e.call(f"/digests/{vid4}/flags", {"dismissed": True})
    check("hidden digests aren't counted", e.call("/status")[1]["total"] == before - 1)

    print("One scheduler, one check at a time")
    (data / "channels.txt").write_text("https://127.0.0.1:9/@nobody\n")
    first = e.call("/subscriptions")[1]["schedule"]
    other = Engine(env)
    engines.append(other)
    time.sleep(1)
    second = other.call("/subscriptions")[1]["schedule"]
    check("only the first engine schedules",
          first["is_scheduler"] and not second["is_scheduler"], (first, second))
    hold = subprocess.Popen(
        [PYTHON, "-c",
         "import sys; sys.path.insert(0, sys.argv[1]); import youtube_to_markdown as y, time\n"
         "l = y.ProcessLock('poll'); print(l.acquire(), flush=True); time.sleep(60)", str(SCRIPT.parent)],
        env=env, cwd=tmp, stdout=subprocess.PIPE, text=True)
    check("poll lock taken", hold.stdout.readline().strip() == "True")
    check("a second check is refused",
          e.call("/schedule/run", {})[1].get("status") == "already_running")
    out = subprocess.run([PYTHON, str(SCRIPT), "watch", "run"], env=env, cwd=tmp,
                         capture_output=True, text=True)
    check("so is `yt2md watch run`", "already" in (out.stdout + out.stderr).lower(),
          out.stdout + out.stderr)
    hold.kill()
    hold.wait()
    e.close()
    deadline = time.time() + 40
    while time.time() < deadline and not second["is_scheduler"]:
        time.sleep(1)
        second = other.call("/subscriptions")[1]["schedule"]
    check("the other engine takes over", second["is_scheduler"])
    e = other

    print("A browser whose cookies can't be read")
    # An empty home has no Firefox profile. Nothing here touches the network.
    code = """
import json, sys
sys.path.insert(0, sys.argv[1])
import time
time.sleep = lambda s: None
from youtube_to_markdown import _YtDlp, _download_with_retries
from yt_dlp.utils import DownloadError
def private(ydl):
    ydl.cookiejar
    raise DownloadError("ERROR: Private video. Sign in to watch.")
def error(browser):
    try:
        _YtDlp(browser).run({"quiet": True}, private)
    except Exception as e:
        return type(e).__name__ + ": " + str(e)
yt = _YtDlp("firefox")
def tries(message, fail_first):
    class Yt:
        n = 0
        def run(self, opts, action):
            self.n += 1
            if self.n <= fail_first:
                raise DownloadError(message)
    y = Yt()
    sys.stdout = sys.stderr
    try:
        _download_with_retries(y, {}, "u")
        ok = True
    except DownloadError:
        ok = False
    sys.stdout = sys.__stdout__
    return [ok, y.n]
print(json.dumps([yt.run({"quiet": True}, lambda ydl: len(ydl.cookiejar)),
                  yt.unreadable, error("firefox"), error(""),
                  [tries("HTTP Error 403: Forbidden", 2), tries("HTTP Error 403: Forbidden", 99),
                   tries("Video unavailable", 99)]]))
"""
    home = tmp / "home"
    home.mkdir()
    homes = dict.fromkeys(("USERPROFILE", "APPDATA", "LOCALAPPDATA") if WIN else ("HOME",), str(home))
    out = subprocess.run([PYTHON, "-c", code, str(Path(SCRIPT).parent)], cwd=tmp,
                         env={**env, **homes}, capture_output=True, text=True)
    left, why, unread, none, tries = json.loads(out.stdout or '[null, "", "", "", []]')
    check("carries on without them", left == 0 and "firefox" in why, out.stderr[-500:])
    check("and says so in the log", "carrying on without them" in out.stderr, out.stderr[-500:])
    check("a private video says cookies are needed",
          "Private video" in unread and "couldn't be read" in unread, unread)
    check("other errors are left alone",
          none == "DownloadError: ERROR: Private video. Sign in to watch.", none)
    check("a refused download is tried again, others aren't",
          tries == [[True, 3], [False, 6], [False, 1]], tries)

    print("Prices from the providers' pages")
    def labels(s, key="panel_model"):
        return {m["id"]: m["label"] for m in s["model_options"][key]}
    now = time.localtime()
    today = f"{now.tm_mday} {time.strftime('%B %Y', now)}"
    s = e.call("/settings/refresh-prices", {})[1]
    check("says where prices come from and when they were read", s["prices"]["text"] ==
          f"From Anthropic's pricing page, read {today}." and not s["prices"]["problem"]
          and s["prices"]["url"].startswith("https://"), s["prices"])
    check("lists the page's models with their prices", labels(s) == {
        "": "Recommended: claude-opus-4-7 ($5 / $25)", "claude-opus-5-6": "claude-opus-5-6 ($4 / $20)",
        "claude-opus-5": "claude-opus-5 ($5 / $25)", "claude-opus-4-7": "claude-opus-4-7 ($5 / $25)",
        "claude-sonnet-4-6": "claude-sonnet-4-6 ($3 / $15)",
        "claude-haiku-4-5": "claude-haiku-4-5 ($1 / $5)"}, labels(s))
    page = PAGES["anthropic"]
    was = e.call("/estimate", {"path": three})[1]["est_usd"]
    PAGES["anthropic"] = re.sub(r".*Opus 4.7.*\n", "", page).replace(
        "| $3 /", "| $4 /").replace("| $15 /", "| $30 /")
    s = e.call("/settings/refresh-prices", {})[1]
    check("a new price is used", labels(s)["claude-sonnet-4-6"].endswith("($4 / $30)"), labels(s))
    check("a dropped model gives way to the newest of its family",
          labels(s)[""] == "Recommended: claude-opus-5-6 ($4 / $20)", labels(s))
    now_usd = e.call("/estimate", {"path": three})[1]["est_usd"]
    check("estimates follow", now_usd != was, (was, now_usd))
    for what, broken in (("changed", "<html>New design</html>"),
                         ("absurd", re.sub(r"\$(\d)", r"$9\1", page))):
        PAGES["anthropic"] = broken
        kept = e.call("/settings/refresh-prices", {})[1]
        check(f"{what} page: old prices stay and it says so", labels(kept) == labels(s)
              and "couldn't be read" in kept["prices"]["problem"]
              and today in kept["prices"]["text"], kept["prices"])
    PAGES["anthropic"] = page
    s = e.call("/settings/refresh-prices", {})[1]
    check("and it recovers", not s["prices"]["problem"]
          and labels(s)["claude-sonnet-4-6"].endswith("($3 / $15)"), s["prices"])

    print("Saving mode")
    def change():
        return e.call("/status")[1]["model_change"]
    check("the dropped model was noted, and that it came back",
          len(json.loads((data / "model_changes.json").read_text())["changes"]) == 2)
    e.call("/model-change/seen", {})
    check("a note is shown once", change() is None)
    check("off until asked for", s["values"]["saving_mode"] == "off" and not s["saving"]["on"])
    s = e.call("/settings", {"saving_mode": "on"})[1]
    check("a lower price per token isn't enough if the job costs more", s["saving"]["on"]
          and "Nothing cheaper" in s["saving"]["text"] and change() is None
          and "opus-4-7" in labels(s)[""], s["saving"])
    e.call("/settings", {"saving_mode": "off", "digest_model": "claude-sonnet-4-6"})
    PAGES["anthropic"] = page.replace("| $4 / MTok | $5 /", "| $2 / MTok | $2.5 /").replace(
        "$20 / MTok |", "$10 / MTok |").replace("| Claude Haiku 4.5", "| Claude Haiku 5.5 | $0.10 / "
        "MTok | $0.125 / MTok | $0.20 / MTok | $0.01 / MTok | $0.50 / MTok |\n| Claude Sonnet 5.6 "
        "| $1 / MTok | $1.25 / MTok | $2 / MTok | $0.10 / MTok | $5 / MTok |\n| Claude Haiku 4.5")
    s = e.call("/settings/refresh-prices", {})[1]
    check("while off it says what it would do", "opus-4-7" in labels(s)[""] and change() is None
          and s["saving"]["text"].startswith("If you turn it on: the panel uses claude-opus-5-6 "
                                             "instead of claude-opus-4-7"), s["saving"])
    def typical(s):  # what a typical video costs, without and with slides
        return [float(x) for x in re.findall(r"\$(\d+\.\d+)", json.dumps(s["api_keys"][0]))[:2]]
    before = typical(s)
    s = e.call("/settings", {"saving_mode": "on"})[1]
    check("on: cheaper models of the same family are used", "opus-5-6" in labels(s)[""]
          and "topic tagging and slide finder use claude-haiku-5-5 instead of claude-haiku-4-5"
          in s["saving"]["text"], s["saving"])
    check("a model the user chose stays", s["values"]["digest_model"] == "claude-sonnet-4-6"
          and "sonnet-5-6 instead" not in s["saving"]["text"].split(";")[0], s["saving"])
    after = typical(s)
    check("a typical video gets cheaper", len(before) == len(after) == 2
          and after[0] < before[0] and after[1] < before[1], (before, after))
    note = change()
    check("the app is told what changed and what it saves", note
          and "The panel uses claude-opus-5-6 instead of claude-opus-4-7" in note["text"]
          and " less for a typical video with slides." in note["text"]
          and note["text"] == s["saving"]["text"]
          and s["saving"]["last"].startswith("Since "), note)
    e.call("/model-change/seen", {})
    s = e.call("/settings", {"saving_mode": "off", "digest_model": ""})[1]
    check("off again: back to the usual models, and it says so", "opus-4-7" in labels(s)[""]
          and "claude-opus-4-7 instead of claude-opus-5-6" in change()["text"]
          and " more for " in change()["text"], change())
    e.call("/model-change/seen", {})
    PAGES["anthropic"] = page
    e.call("/settings/refresh-prices", {})
    kept = (data / "settings.json").read_text()
    old = {k: v for k, v in json.loads(kept).items() if k != "saving_mode"}
    (data / "settings.json").write_text(json.dumps({
        **old, "digest_model": "claude-sonnet-4-6", "panel_model": "claude-opus-5"}))
    v = e.call("/settings")[1]["values"]
    check("a default saved by an older version isn't taken for a choice",
          (v["digest_model"], v["panel_model"]) == ("", "claude-opus-5"), v)
    (data / "settings.json").write_text(kept)

    print("OpenAI and Gemini")
    check("a wrong key is refused", e.call("/settings/api-key", {
        "provider": "openai", "key": "sk-proj-wrong-key-000000"}) ==
        (400, {"error": "OpenAI didn't accept this API key."}))
    check("a key never goes to another company", "Anthropic" in e.call("/settings/api-key", {
        "provider": "openai", "key": "sk-ant-good-0000000000000"})[1]["error"])
    e.call("/settings", {"llm_backend": "openai"})
    check("a provider without a key says so", "OpenAI" in e.call("/setup")[1]["llm"]["reason"])
    for provider, key, model, usd in (
            # 600 new, 400 cached and 500 output tokens each. The digest model
            # writes, picks pictures and does the takeaway; then panel, tags.
            ("openai", "sk-proj-good-key-000000000", "gpt-6.2-sol",
             3 * (600 * 2 + 400 * .1 + 500 * 10) + (600 * 8 + 400 * .4 + 500 * 40)
             + (600 * .1 + 400 * .01 + 500 * .5)),
            ("gemini", "AIzagood00000000000000000000", "gemini-helium",
             3 * (600 * 1.5 + 400 * .075 + 500 * 7.5) + (600 * 4 + 400 * .2 + 500 * 20)
             + (600 * .3 + 400 * .03 + 500 * 2.5))):
        code, s = e.call("/settings/api-key", {"provider": provider, "key": key})
        check(f"{provider}: key saved and masked", code == 200 and key not in json.dumps(s)
              and next(k for k in s["api_keys"] if k["id"] == provider)["saved"], s)
        # A Claude model left in settings must not reach another provider.
        e.call("/settings", {"llm_backend": provider, "digest_model": "claude-sonnet-4-6"})
        s = e.call("/settings")[1]
        check(f"{provider}: another provider's model isn't offered",
              s["values"]["digest_model"] == "" and s["model_options"]["digest_model"][0]
              ["label"].startswith(f"Recommended: {model} ($"), s)
        est = e.call("/estimate", {"path": str(rec / f"{provider}.mp4")})[1]
        check(f"{provider}: estimate", est["basis"] == "a typical video"
              and est["llm"]["backend"] == provider, est)
        give_transcript(est["video_id"])
        Stub.seen.clear()
        done = e.wait_job(e.call("/digest", {"path": str(rec / f"{provider}.mp4"),
                                             "confirm": True})[1]["job"])
        docs = e.call(f"/digests/{est['video_id']}")[1]["documents"]
        check(f"{provider}: digest, panel and takeaway", done["phase"] == "done" and
              set(docs) == {"digest", "panel", "takeaway"}
              and "thinking aloud" not in json.dumps(docs), (done, list(docs)))
        check(f"{provider}: every call went to it", len(Stub.seen) == 5
              and {c[0] for c in Stub.seen} == {provider} and any(c[2] for c in Stub.seen),
              Stub.seen)
        rows = [json.loads(x) for x in (data / "logs/llm_usage.jsonl").read_text().splitlines()]
        got = sum(r["cost_usd"] for r in rows if r["video_id"] == est["video_id"])
        check(f"{provider}: cost", abs(got - usd / 1e6) < 1e-4, (got, usd / 1e6))
    check("answer formats both accept", not Stub.problems, Stub.problems)
    code = """
import datetime, json, os, sys, threading, http.server, time, types
sys.path.insert(0, sys.argv[1])
import youtube_to_markdown as y
from pydantic import BaseModel
time.sleep = lambda s: None
class Answer(BaseModel):
    title: str = "x"
script, bodies = [], []
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_POST(self):
        bodies.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        status, body = script.pop(0)
        out = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ["ANTHROPIC_BASE_URL"] = f"http://127.0.0.1:{srv.server_port}"
os.environ["OPENAI_BASE_URL"] = os.environ["GEMINI_BASE_URL"] = f"http://127.0.0.1:{srv.server_port}"
def run(b, answers, parse=False, model="m"):
    script[:], bodies[:] = answers, []
    kw = dict(system="s", user_text="u", model=model, max_tokens=100)
    try:
        r = b.parse(schema=Answer, **kw)[0].title if parse else b.text(**kw)[0]
    except y.LLMError as e:
        r = "error: " + str(e)
    return [r, len(bodies)]
o, g = y.OpenAIBackend("k"), y.GeminiBackend("k")
def oa(text, **kw):
    return (200, {"status": "completed", "output": [{"type": "message", "content": [
        {"type": "output_text", "text": text}]}], **kw})
def ge(text, why="STOP"):
    return (200, {"candidates": [{"finishReason": why, "content": {"parts": [{"text": text}]}}]})
def an(text, why="end_turn"):
    return (200, {"id": "x", "type": "message", "role": "assistant", "model": "m", "stop_reason": why,
        "stop_sequence": None, "usage": {"input_tokens": 1, "output_tokens": 1},
        "content": [{"type": "text", "text": text}] if text else []})
def room(model):
    return run(a, [an("fine")], model=model)[0], bodies[0]["max_tokens"]
a = y.AnthropicAPIBackend("k")
def input_price(model, day):
    class D(datetime.date):
        today = classmethod(lambda c: datetime.date.fromisoformat(day))
    real, datetime.date = datetime.date, D
    try:
        return y.official_prices("gemini")[model]["input"]
    finally:
        datetime.date = real
def err(status, message, code=""):
    return (status, {"error": {"message": message, "code": code}})
cut = {"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}}
def cost(tokens):
    return y.estimate_cost_usd("gpt-6.2-sol", types.SimpleNamespace(input_tokens=tokens, output_tokens=1000))
def saved(choice):
    y._settings_file().write_text(json.dumps({"llm_backend": choice}))
    return y.load_settings()["llm_backend"]
old = y._settings_file().read_text()
names = [saved(c) for c in ("api", "claude-code", "claude-code-pty", "gemini")]
y._settings_file().write_text(old)
print(json.dumps({
    "busy": run(o, [err(429, "slow down"), err(503, "busy"), oa("fine")]),
    "still busy": run(g, [err(503, "busy")] * 9),
    "no credit": run(o, [err(429, "quota", "insufficient_quota")] * 9),
    "bad key": run(o, [err(401, "Incorrect API key provided: sk-secret")]),
    "no reasoning": [run(o, [err(400, "Unsupported parameter: reasoning.effort"), oa("fine")]),
                     "reasoning" in bodies[0], "reasoning" in bodies[1]],
    "no thinking": run(g, [err(400, "Thinking level is not supported"), ge("fine")]),
    "cut json": [run(o, [oa('{"title": "a', **cut)], True), run(g, [ge('{"ti', "MAX_TOKENS")], True)],
    "cut prose": [run(o, [oa("half", **cut)]), run(g, [ge("half", "MAX_TOKENS")])],
    "refused": [run(o, [(200, {"output": [{"type": "message", "content": [
                    {"type": "refusal", "refusal": "no"}]}]})]),
                run(g, [(200, {"promptFeedback": {"blockReason": "SAFETY"}})])],
    "a field called title": run(g, [ge('{"title": "kept"}')], True),
    "long": round(cost(300_000) / (cost(272_000) - 0.01 + 28_000 * 2e-6 + 0.0075), 3),
    "names": names,
    "room": [room("claude-sonnet-4-6"), room("claude-opus-5-6")],
    "claude cut": [run(a, [an('{"ti', "max_tokens")], True)[0], run(a, [an("half", "max_tokens")])[0]],
    "claude refused": run(a, [an("", "refusal")])[0],
    "dated": [input_price("gemini-3.6-flash", d) for d in ("2026-12-31", "2099-01-01")],
    "unknown": y.estimate_cost_usd("gpt-99", types.SimpleNamespace(input_tokens=1_000_000)),
}))
"""
    out = subprocess.run([PYTHON, "-c", code, str(Path(SCRIPT).parent)], cwd=tmp, env=env,
                         capture_output=True, text=True)
    r = json.loads(out.stdout or "null")
    check("odd answers were tried", bool(r), out.stderr[-800:])
    r = r or {}
    check("a busy provider is tried again", r["busy"] == ["fine", 3], r["busy"])
    check("but not for ever", r["still busy"][1] == 4 and "503" in r["still busy"][0], r["still busy"])
    check("no credit isn't retried", r["no credit"][1] == 1 and "credit" in r["no credit"][0])
    check("a key isn't repeated in errors", "sk-secret" not in r["bad key"][0], r["bad key"])
    check("models without a thinking setting work", r["no reasoning"] == [["fine", 2], True, False]
          and r["no thinking"] == ["fine", 2], (r["no reasoning"], r["no thinking"]))
    check("a cut-off answer is an error in JSON, kept in prose",
          all("ran out of room" in x[0] for x in r["cut json"])
          and [x[0] for x in r["cut prose"]] == ["half", "half"], (r["cut json"], r["cut prose"]))
    check("a refusal says so", all("declined" in x[0] for x in r["refused"]), r["refused"])
    check("a field called title survives", r["a field called title"] == ["kept", 1])
    check("old settings still load", r["names"] == ["anthropic", "auto", "auto", "gemini"], r["names"])
    check("long requests cost more", r["long"] > 1.8, r["long"])
    check("Claude models that think get room for it", r["room"][0] == ["fine", 100]
          and r["room"][1][0] == "fine" and r["room"][1][1] > 10_000, r["room"])
    check("Claude: a cut-off or refused answer is handled the same way",
          "ran out of room" in r["claude cut"][0] and r["claude cut"][1] == "half"
          and "declined" in r["claude refused"], (r["claude cut"], r["claude refused"]))
    billed = [json.loads(x) for x in (data / "logs/llm_usage.jsonl").read_text().splitlines()]
    check("answers that can't be used are still counted",
          {"anthropic", "openai", "gemini"} == {x["backend"] for x in billed
                                                if x["kind"] == "unusable_answer"})
    check("an announced price change starts on its day", r["dated"] == [0.75, 1.5], r["dated"])
    check("a model without a price isn't counted as free", r["unknown"] == 16, r["unknown"])
    e.call("/settings", {"llm_backend": "anthropic", "digest_model": ""})

    print("Things that go wrong in the background")
    code = """
import json, os, sys, types
from pathlib import Path
sys.path.insert(0, sys.argv[1])
real, sys.stdout = sys.stdout, sys.stderr
import time
clock = [0.0]
time.sleep = lambda s: clock.__setitem__(0, clock[0] + s)
time.monotonic = lambda: clock[0]
import youtube_to_markdown as y
out, data, NS = {}, y.get_data_dir(), types.SimpleNamespace

out["captions"] = y._pick_caption_lang({"language": "en", "subtitles": {"live_chat": [{}]},
    "automatic_captions": {"en": [{"ext": "srt"}]}})
srt = [{"ext": "srt"}]
def pick(language, *auto):
    return (y._pick_caption_lang({"language": language, "automatic_captions": dict.fromkeys(auto, srt)})
            or [None])[0]
out["original captions"] = [pick("en-US", "ar", "en", "ar-orig", "en-orig"),
                            pick("es", "en", "en-orig", "es-orig", "es"),
                            pick(None, "ar", "en", "fr-orig"), pick("en-US", "ar", "en"), pick("en")]
from yt_dlp.utils import DownloadError
def captions(refusals, message="ERROR: Unable to download video subtitles for 'en': HTTP Error 429"):
    calls = []
    class Yt:
        def run(self, opts, action):
            calls.append(opts["writesubtitles"])
            if opts["writesubtitles"] and calls.count(True) <= refusals:
                raise DownloadError(message)
    try:
        got = y._download_with_captions(Yt(), {"writesubtitles": True, "writeautomaticsub": True}, "u")
    except DownloadError:
        got = "error"
    return [got, calls]
out["refused captions"] = [captions(0), captions(1), captions(9), captions(9, "Video unavailable")]
out["live link"] = y._VIDEO_ID_RE.findall("https://www.youtube.com/live/abcdefghijk?x=1")

y.cmd_watch_add(NS(url="@one")); y.cmd_watch_add(NS(url="@two"))
y.save_state({"channels": {c: {"seen": ["old"]} for c in y.read_channels()}})
def videos(url):
    if "one" in url:
        raise RuntimeError("no such channel")
    return ["old", "new"]
digested = []
y._list_channel_videos = videos
y._batch_capable = lambda *a, **k: False
y._digest_video = lambda vid, *a, **k: (digested.append(vid), (0, ""))[1]
out["poll"] = [y._poll_subscriptions(), digested]
y.cmd_watch_remove(NS(url="@one"))
out["channels"] = y.read_channels()

def quick():
    got = y.start_quick_digest("https://youtu.be/quickquick1")
    return got["status"]
really, y.digest_video = y.digest_video, lambda url: {"status": "started"}
out["quick"] = [quick()]
limit, y.ASK_ABOVE_USD = y.ASK_ABOVE_USD, 0.0
out["quick"].append(quick())
y.ASK_ABOVE_USD = limit
budget, y._budget_message = y._budget_message, lambda *a: "over budget"
out["quick"].append(quick())
y._budget_message = budget
there = data / "digests" / "quickquick1" / "digest.md"
there.parent.mkdir(parents=True); there.write_text("x")
out["quick"].append(quick())
there.unlink(); there.parent.rmdir()
out["quick"].append(y.start_quick_digest("https://youtu.be/quickquick1", 9 * 3600)["status"])
y.digest_video = really

def entry(id, ts=None, **k):
    return {"id": id, "title": id, "timestamp": ts, "url": "https://www.youtube.com/watch?v=" + id,
            "thumbnails": [{"url": f"https://i.ytimg.com/{id}/s.jpg", "width": 1},
                           {"url": f"https://i.ytimg.com/{id}/l.jpg", "width": 9}], **k}
pages = {
    "ytsearch24:two words": {"entries": [
        entry("found000001", channel="C"), entry("live0000001", live_status="is_live"),
        entry("soon0000001", live_status="is_upcoming"), {"id": "UCchannelpage"}, None,
        entry("short000001", url="https://www.youtube.com/shorts/short000001"),
        entry("found000002", thumbnails=[{"url": "https://elsewhere.example/x.jpg"}])]},
    "@tabs": {"channel": "Tabs", "entries": [{"entries": [entry("tab00000001", 50)]},
                                              {"entries": [entry("both0000001", 10)]}]},
    "@flat": {"channel": "Flat", "entries": [entry("flat0000001", 30), entry("both0000001", 10),
                                              entry("undated0001")]},
}
listed, pictures = [], []
class Listing:
    def __init__(self, browser=""): self.browser = browser
    def run(self, opts, action): return action(self)
    def extract_info(self, url, download):
        assert download is False
        listed.append([url, self.browser])
        if url == "@private" and self.browser: return {"entries": [entry("private0001", 40)]}
        if url not in pages: raise DownloadError("ERROR: gone\\nmore")
        return pages[url]
def picture(url, path, **k):
    pictures.append(url); path.parent.mkdir(parents=True, exist_ok=True); path.write_bytes(b"p")
    return True
kept = y._YtDlp, y.download_image, y.read_channels, y.load_settings
y._YtDlp, y.download_image = Listing, picture
y.read_channels = lambda: ["@tabs", "@gone", "@flat", "@private"]
y.load_settings = lambda: {"cookies_from_browser": "safari"}
found = y.search_youtube("  two   words ")
out["search"] = [[v["id"], v["channel"], Path(v["cover"]).name] for v in found]
out["search pictures"], out["no words"] = list(pictures), y.search_youtube("  ")
out["search cookies"] = [b for _, b in listed]
try: y.search_youtube("nothing")
except RuntimeError as e: out["search error"] = str(e)
listed.clear()
feed = y.subscription_feed()
out["feed"] = [[v["id"] for v in feed["videos"]], feed["sources"], feed["failed"]]
out["feed channels"] = [v["channel"] for v in feed["videos"][:3]]
count = []
for fresh in (False, True):
    listed.clear(); y.subscription_feed(fresh); count.append(sorted({u for u, _ in listed}))
out["feed reuse"] = count
y._YtDlp, y.download_image, y.read_channels, y.load_settings = kept

out["percent"] = [y._download_percent(t) for t in (
    "", "[download]  50.0% of   80.00KiB at 1MiB/s",
    "[download] 100% of 80.00KiB\\n[download]  42.3% of ~ 200.00MiB at 9MiB/s",
    "[download]  42.3% of 200.00MiB\\n[download] 100% of 200.00MiB\\n[download]  5.0% of 12.00MiB")]
fetched = []
y.download_image = lambda url, path: fetched.append([url, Path(path).name])
y._create_job(kind="digest", video_id="introduced1", args=["u"], source="app", cwd=data)
with y._library_connect() as c:
    mine = c.execute("SELECT id FROM jobs WHERE video_id='introduced1'").fetchone()[0]
y._this_job = mine
y._introduce_job("someoneelse", "Wrong", "http://x/wrong.jpg")
y._introduce_job("introduced1", "Its name", "http://x/pic.jpg")
y._this_job = 0
y._introduce_job("introduced1", "No job", "http://x/none.jpg")
out["introduced"] = [y.get_job(mine)["title"], fetched]
with y._library_connect() as c:
    c.execute("DELETE FROM jobs")

started = []
y.spawn_job = lambda args, **k: started.append(args) or {"status": "started"}
job = y._create_job(kind="digest", video_id="abcdefghijk", args=["u", "--no-panel", "--no-takeaway"],
                    source="subscription", cwd=data)
with y._library_connect() as c:
    c.execute("UPDATE jobs SET phase='error'")
    row = c.execute("SELECT id FROM jobs").fetchone()[0]
y.retry_job(row)
out["retry"] = started

def no_link(*a): raise OSError()
def half(src, dst):
    Path(dst).write_bytes(b"half"); raise OSError("disk full")
os.link, y.shutil.copy2 = no_link, half
clip = data.parent / "recordings" / "clip one.mp4"
try: y.stage_local_recording(clip, digests_dir=data / "half")
except OSError: pass
out["half copy"] = [q.name for q in data.rglob("*") if q.is_file() and q.read_bytes() == b"half"]

class Batches:
    def __init__(s, **k): s.k, s.log = k, []
    def create(s, requests): return NS(id="b")
    def cancel(s, id): s.log.append("cancel"); s.k["ends"] = clock[0] + 60
    def retrieve(s, id):
        s.log.append("ask")
        if len(s.log) == 1: raise ConnectionError()
        return NS(processing_status="ended" if clock[0] >= s.k["ends"] else "in_progress")
    def results(s, id):
        msg = NS(content=[NS(type="text", text="done")], usage=None, stop_reason="end_turn")
        return [NS(custom_id="v", result=NS(type="succeeded", message=msg))]
def batch(ends):
    b = Batches(ends=ends); a = y.AnthropicAPIBackend("k")
    a._client = NS(messages=NS(batches=b))
    clock[0] = 0
    r = a.text_batch([("v", "s", "u", "claude-opus-4-7", 100)], timeout_secs=300)
    return [{k: v[0] for k, v in r.items()}, "cancel" in b.log]
out["batch"] = [batch(100), batch(10**9)]
real.write(json.dumps(out))
"""
    trouble = tmp / "trouble"
    trouble.mkdir()
    r = subprocess.run([PYTHON, "-c", code, str(Path(SCRIPT).parent)], cwd=tmp,
                       env={**env, "YT2MD_DATA": str(trouble)}, capture_output=True, text=True)
    got = json.loads(r.stdout) if r.returncode == 0 else {}
    check("those checks ran", bool(got), r.stderr[-1500:])
    if got:
        check("a livestream's chat isn't taken for captions", "live_chat" not in str(got["captions"])
              and "en" in str(got["captions"]), got["captions"])
        check("the original captions are preferred to translated ones",
              got["original captions"] == ["en-orig", "es-orig", "fr-orig", "en", None],
              got["original captions"])
        check("refused captions don't stop the video", got["refused captions"] == [
            [True, [True]], [True, [True, False, True]], [False, [True, False, True]],
            ["error", [True]]], got["refused captions"])
        check("a /live/ link is understood", got["live link"] == ["abcdefghijk"])
        check("one bad channel doesn't stop the others", got["poll"] == [1, ["new"]], got["poll"])
        check("a channel is removed by its @name", len(got["channels"]) == 1
              and "two" in got["channels"][0], got["channels"])
        check("a cheap video starts at once; a dear, blocked or known one asks",
              got["quick"] == ["started", "ask", "ask", "ask", "ask"], got["quick"])
        check("a search leaves out Shorts, streams and strange pictures", got["search"] == [
            ["found000001", "C", "found000001.jpg"], ["found000002", "", ""]]
              and got["search pictures"] == ["https://i.ytimg.com/found000001/l.jpg"], got["search"])
        check("a search uses no sign-in", got["search cookies"] == [""] and got["no words"] == [],
              got["search cookies"])
        check("a failed search says why", got.get("search error")
              == "YouTube's search didn't answer: gone", got.get("search error"))
        check("subscriptions are merged, newest first, naming the bad one", got["feed"] == [
            ["tab00000001", "private0001", "flat0000001", "both0000001", "undated0001"], 4,
            [{"url": "@gone", "error": "gone"}]], got["feed"])
        check("a video names its channel", got["feed channels"] == ["Tabs", "", "Flat"],
              got["feed channels"])
        check("listings are reused until asked again", got["feed reuse"] == [
            ["@gone"], ["@flat", "@gone", "@private", "@tabs"]], got["feed reuse"])
        check("download progress follows the video, not its captions or sound",
              got["percent"] == [None, None, 42, 100], got["percent"])
        check("a waiting video gets its name and picture",
              got["introduced"] == ["Its name", [["http://x/pic.jpg", "thumbnail.jpg"]]],
              got["introduced"])
        check("a retried digest makes its panel too", got["retry"] == [["u"]], got["retry"])
        check("an interrupted copy leaves nothing behind", got["half copy"] == [], got["half copy"])
        check("a batch survives a dropped connection", got["batch"][0] == [{"v": "done"}, False],
              got["batch"])
        check("a slow batch is cancelled, keeping what was finished",
              got["batch"][1] == [{"v": "done"}, True], got["batch"])

    def pipeline(*args):
        return subprocess.run([PYTHON, str(SCRIPT), *map(str, args)], cwd=tmp, env=env,
                              capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=120)
    silent, empty = rec / "silent.mp4", tmp / "empty.srt"
    subprocess.run([ffmpeg, "-v", "error", "-f", "lavfi", "-i",
                    "testsrc=duration=5:size=320x180:rate=5", "-pix_fmt", "yuv420p", str(silent)],
                   check=True)
    empty.write_text("")
    before = Stub.calls
    r = pipeline(silent, "-o", tmp / "silent.md")
    check("a recording without sound says so", r.returncode and "has no sound" in r.stderr
          and "Traceback" not in r.stderr, r.stderr[-500:])
    r = pipeline(rec / "clip one.mp4", empty, "-o", tmp / "empty.md")
    check("nothing said, nothing spent", r.returncode and "No speech found" in r.stderr
          and Stub.calls == before, r.stderr[-500:])

    print("Settings, budget and bulk spending")
    check("bad choice refused", e.call("/settings", {"whisper_model": "giant"})[0] == 400)
    check("unknown setting refused", e.call("/settings", {"budget_block_usd": 1})[0] == 400)
    e.call("/settings", {"whisper_model": "tiny"})
    s = e.call("/settings")[1]
    check("setting saved", s["values"]["whisper_model"] == "tiny")
    check("API key is masked", "stub-key" not in json.dumps(s), s["api_keys"])
    check("bad interval refused", e.call("/schedule", {"poll_interval_hours": "nan"})[0] == 400)
    check("interval saved", e.call("/schedule", {"poll_interval_hours": 12})[1]
          ["poll_interval_hours"] == 12)
    status, feed = e.call("/discover")
    check("a subscription that can't be read is named", status == 200 and feed["videos"] == []
          and [f["url"] for f in feed["failed"]] == ["https://127.0.0.1:9/@nobody"], feed)
    check("an empty search finds nothing", e.call("/discover/search?q=+")[1] == {"videos": []})
    check("backfill needs a known source",
          e.call("/backfill/start", {"url": "https://x", "confirm_count": "1"})[0] == 400)
    settings = json.loads((data / "settings.json").read_text())
    settings["budget_block_usd"] = 0.0001
    (data / "settings.json").write_text(json.dumps(settings))
    before = Stub.calls
    blocked = e.call("/digest", {"path": three, "confirm": True})[1]
    check("budget block stops a digest", blocked.get("status") == "blocked", blocked)
    check("and a panel", e.call(f"/digests/{vid}/generate", {"kind": "panel"})[0] == 400)
    check("without calling a model", Stub.calls == before)
    check("delete needs confirming", e.call(f"/digests/{vid2}/delete", {})[0] == 400)
    e.call(f"/digests/{vid2}/delete", {"confirm": True})
    check("delete", not (data / "digests" / vid2).exists())
except Exception as err:
    import traceback
    traceback.print_exc()
    failures.append(f"stopped early: {err}")
finally:
    for x in engines:
        if x.proc.poll() is None:
            x.close()
    if os.environ.get("YT2MD_KEEP_LIBRARY"):
        shutil.copytree(data, os.environ["YT2MD_KEEP_LIBRARY"], dirs_exist_ok=True)
    if failures:
        print(f"\n{len(failures)} failed: {', '.join(failures)}\nLeft for a look: {tmp}")
        if (tmp / "engine.log").exists():
            log = (tmp / "engine.log").read_text(encoding="utf-8", errors="replace")
            print("End of the engine's log:\n" + "\n".join(log.splitlines()[-40:]))
    else:
        shutil.rmtree(tmp, ignore_errors=WIN)  # Windows keeps files that are still open
        print("\nAll passed")
# The Ideas page has its own stand-ins, so it is checked in a file of its own.
ideas = subprocess.run([sys.executable, str(Path(__file__).with_name("check_ideas.py")),
                        *sys.argv[1:]])
# The rules that only need the source read, not run.
rules = subprocess.run([sys.executable, str(Path(__file__).with_name("check_rules.py"))])
sys.exit(bool(failures) or ideas.returncode != 0 or rules.returncode != 0)
