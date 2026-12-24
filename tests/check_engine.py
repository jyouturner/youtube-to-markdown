"""End-to-end check of `yt2md engine` and the job, lock and tool code under it.

    uv run python tests/check_engine.py
    uv run python tests/check_engine.py desktop/dist/yt2md.app   # the packaged engine

Free and self-contained: it builds a throwaway library with a short generated
clip, and answers every Claude call from a stub server on this machine, so it
never reads ~/yt2md, never loads a .env and can't spend anything. Needs ffmpeg.
Takes about a minute.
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
BUNDLE = Path(sys.argv[1]).resolve() / "Contents/Resources/engine" if len(sys.argv) > 1 else None
if BUNDLE:
    PYTHON, SCRIPT = str(BUNDLE / "python/bin/python3"), BUNDLE / "youtube_to_markdown.py"
failures = []


def check(name, ok, detail=""):
    print(("  ok    " if ok else "  FAIL  ") + name + (f"  [{detail}]" if not ok else ""),
          flush=True)
    if not ok:
        failures.append(name)


# ---- a stand-in for the Anthropic API ----

class Stub(http.server.BaseHTTPRequestHandler):
    delay = 0.0
    calls = 0

    def log_message(self, *a):
        pass

    def do_POST(self):
        req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        Stub.calls += 1
        time.sleep(Stub.delay)
        blob = json.dumps(req)
        if "start_time" in blob and "overview" in blob and "output" in blob:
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
        else:
            text = "Stub prose about the clip, see [0:06](/x/media.mp4#t=6)."
        out = json.dumps({
            "id": "msg_1", "type": "message", "role": "assistant", "model": req["model"],
            "content": [{"type": "text", "text": text}], "stop_reason": "end_turn",
            "stop_sequence": None, "usage": {"input_tokens": 100, "output_tokens": 50}}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        try:
            self.wfile.write(out)
        except OSError:
            pass


stub = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Stub)
threading.Thread(target=stub.serve_forever, daemon=True).start()


# ---- the engine under test ----

class Engine:
    def __init__(self, env, *flags):
        self.proc = subprocess.Popen(
            [PYTHON, str(SCRIPT), "engine", "--exit-with-parent", *flags],
            cwd=tmp, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=open(tmp / "engine.log", "a"), text=True)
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
            return e.code, json.load(e)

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
    out = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)],
                         capture_output=True, text=True).stdout.strip()
    return bool(out) and not out.startswith("Z")


tmp = Path(tempfile.mkdtemp(prefix="yt2md-check-")).resolve()
data = tmp / "library"
rec = tmp / "recordings"
rec.mkdir()
data.mkdir()
ffmpeg = shutil.which("ffmpeg") or "/opt/homebrew/bin/ffmpeg"
for n, name in enumerate(("clip one", "clip two", "clip three")):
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
(data / "settings.json").write_text(json.dumps({"llm_backend": "api", "tts_provider": "macos"}))

# As bare as the environment a double-clicked app gets.
env = {
    "HOME": os.environ["HOME"], "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
    "TMPDIR": str(tmp), "YT2MD_DATA": str(data),
    "PYTHON_DOTENV_DISABLED": "1", "ANTHROPIC_ADMIN_KEY": "",
    "ANTHROPIC_API_KEY": "sk-ant-stub-key-for-checks-0000",
    "ANTHROPIC_BASE_URL": f"http://127.0.0.1:{stub.server_port}",
}
if BUNDLE:
    env.update(YT2MD_TOOLS_DIR=str(BUNDLE / "bin"), PYTHONDONTWRITEBYTECODE="1", PYTHONNOUSERSITE="1")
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
    addrs = subprocess.run(["lsof", "-nP", "-a", "-p", str(e.proc.pid), "-iTCP", "-sTCP:LISTEN"],
                           capture_output=True, text=True, env={"PATH": "/usr/sbin:/usr/bin"}).stdout
    check("listens on this Mac only", "127.0.0.1:" in addrs and "*:" not in addrs, addrs)

    print("Finding programs without PATH")
    tools = e.call("/setup")[1]["tools"]
    check("ffmpeg and ffprobe found", all(t["path"] for t in tools[:2]), tools)
    if BUNDLE:
        check("and they are the app's own",
              all(t["path"].startswith(str(BUNDLE)) for t in tools[:2])
              and any(t["path"] == str(BUNDLE / "bin/deno") for t in tools), tools)

    print("Adding a recording")
    one = str(rec / "clip one.mp4")
    code, est = e.call("/estimate", {"path": one})
    check("estimates before spending", code == 200 and est["est_usd"] > 0 and not est["exists"], est)
    check("estimate stages nothing", not (data / "digests" / est["video_id"]).exists())
    check("no model was called", Stub.calls == 0)
    check("not a recording", e.call("/estimate", {"path": str(rec / "notes.txt")})[0] == 400)
    check("not a YouTube link", e.call("/estimate", {"url": "https://example.com/x"})[0] == 400)
    check("needs confirming", e.call("/digest", {"path": one})[0] == 400)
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
    check("unknown ID", e.call("/digests/nothere")[0] == 404)
    check("path in an ID", e.call("/digests/..%2F..%2Fetc")[0] == 404)
    e.call(f"/digests/{vid}/flags", {"read": True, "saved": True})
    row = e.call("/library?saved=1")[1]["digests"][0]
    check("read and saved stick", row["read"] and row["user_saved"])
    e.call(f"/digests/{vid}/tags", {"add": ["my-tag"]})
    check("user tag", len(e.call("/library?topic=my-tag")[1]["digests"]) == 1)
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
    with log.open("a") as fh:
        fh.write(f"\n{key} {Path.home()}/private https://r1.googlevideo.com/v?ip=1.2.3.4\n")
    report = e.call(f"/jobs/{j2['job']}/report?app=9.9")[1]["report"]
    check("error report has the details", all(
        t in report for t in ("App: 9.9", "yt-dlp 20", "Cancelled", "~/private")), report)
    check("and nothing private", not any(
        t in report for t in (key, str(Path.home()) + "/", "1.2.3.4")), report)
    check("no report for an unknown job", e.call("/jobs/9999/report")[0] == 404)
    check("engine leaves with its parent", e.close() == 0)
    e = Engine(env)
    engines.append(e)
    snap = e.call("/status")[1]
    row = next(j for j in snap["jobs"] if j["id"] == again["job"])
    check("job still running after a restart", row["phase"] == "running", row)
    Stub.delay = 0.0
    done = e.wait_job(again["job"])
    check("and its result is recorded", done["phase"] == "done" and done["exit_code"] == 0, done)
    Stub.delay = 6.0
    three = str(rec / "clip three.mp4")
    vid3 = e.call("/estimate", {"path": three})[1]["video_id"]
    give_transcript(vid3)
    j3 = e.call("/digest", {"path": three, "confirm": True})[1]
    time.sleep(1.5)
    os.killpg(j3["job_id"], signal.SIGKILL)
    check("a killed job is noticed", e.wait_job(j3["job"])["phase"] == "error")
    Stub.delay = 0.0
    code, audio = e.call(f"/digests/{vid}/generate", {"kind": "audio_takeaway"})
    done = e.wait_job(audio["job"]) if audio.get("job") else audio
    check("free audio job", done.get("phase") == "done", done)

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
    (tmp / "home").mkdir()
    out = subprocess.run([PYTHON, "-c", code, str(Path(SCRIPT).parent)], cwd=tmp,
                         env={**env, "HOME": str(tmp / "home")}, capture_output=True, text=True)
    left, why, unread, none, tries = json.loads(out.stdout or '[null, "", "", "", []]')
    check("carries on without them", left == 0 and "firefox" in why, out.stderr[-500:])
    check("and says so in the log", "carrying on without them" in out.stderr, out.stderr[-500:])
    check("a private video says cookies are needed",
          "Private video" in unread and "couldn't be read" in unread, unread)
    check("other errors are left alone",
          none == "DownloadError: ERROR: Private video. Sign in to watch.", none)
    check("a refused download is tried again, others aren't",
          tries == [[True, 3], [False, 6], [False, 1]], tries)

    print("Settings, budget and bulk spending")
    check("bad choice refused", e.call("/settings", {"whisper_model": "giant"})[0] == 400)
    check("unknown setting refused", e.call("/settings", {"budget_block_usd": 1})[0] == 400)
    e.call("/settings", {"whisper_model": "tiny"})
    s = e.call("/settings")[1]
    check("setting saved", s["values"]["whisper_model"] == "tiny")
    check("API key is masked", "stub-key" not in json.dumps(s), s["api_key"])
    check("bad interval refused", e.call("/schedule", {"poll_interval_hours": "nan"})[0] == 400)
    check("interval saved", e.call("/schedule", {"poll_interval_hours": 12})[1]
          ["poll_interval_hours"] == 12)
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
    if failures:
        print(f"\n{len(failures)} failed: {', '.join(failures)}\nLeft for a look: {tmp}")
    else:
        shutil.rmtree(tmp)
        print("\nAll passed")
sys.exit(bool(failures))
