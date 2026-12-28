# yt2md — Read YouTube instead of watching it

Follow the channels you care about and read their new videos in minutes.
Everything you read stays in a library on your computer that you can
search, question and reuse.

**Download the app:** [Mac (Apple silicon)](https://github.com/jyouturner/youtube-to-markdown/releases/latest/download/yt2md.dmg) ·
[Windows (64-bit)](https://github.com/jyouturner/youtube-to-markdown/releases/latest/download/yt2md-windows-x64.zip) ·
[first steps](#the-desktop-app)

yt2md is a desktop app and a command-line tool. YouTube can already summarize
the video you have open. yt2md is for the videos you'd rather not open at all:

- **A reading list instead of a watch list.** Subscribe to channels and each
  new video arrives as a digest. Or paste one link, or drop in your own
  recording of a meeting or a talk.
- **A library you own.** Every digest, transcript and deck is a plain file on
  your disk. Search across all of them, ask a question and get an answer that
  cites the videos it came from, or export them as Markdown for your notes and
  other AI tools.
- **Your choice of AI.** Use your own Anthropic, OpenAI or Google Gemini key.
  You pay the provider for what you use, usually well under a dollar a video.

### What you get for each video

- **Digest** — a summary split by topic, with the most telling slide or frame
  under each one. Click a timestamp to jump to that moment in the video.
- **Takeaway** — one to three paragraphs with the bottom line, like a friend
  telling you what they got out of it.
- **Transcript** — the exact words, searchable.
- **Panel discussion** — three to five experts chosen for the video's subject
  push back on what the speaker glossed over.
- **Slides** (when you ask) — a PowerPoint deck of the speaker's real slides,
  with the talking-head shots and half-finished animations filtered out.
- **Audio** (when you ask) — the digest, panel or takeaway read aloud.

---

Everything runs on your machine — your videos, your transcripts, your
markdown. The only thing that leaves is the prompts sent to the AI provider you choose
(Anthropic, OpenAI or Google Gemini).

---

## Get it running

### The desktop app

The app has a reader, a video player and background subscription checks from
the menu bar (Mac) or notification area (Windows). It needs an Apple silicon Mac
with macOS 14 or later, or 64-bit Windows 10 or 11 on Intel or AMD. It carries
everything it needs, so you can skip the command-line install below.

| | Download | |
|---|---|---|
| **Mac** | **[yt2md.dmg](https://github.com/jyouturner/youtube-to-markdown/releases/latest/download/yt2md.dmg)** | Apple silicon, macOS 14 or later |
| **Windows** | **[yt2md-windows-x64.zip](https://github.com/jyouturner/youtube-to-markdown/releases/latest/download/yt2md-windows-x64.zip)** | 64-bit Windows 10 or 11 |

These links always fetch the newest version. What changed in it, and older versions,
are on the [Releases page](https://github.com/jyouturner/youtube-to-markdown/releases).

- **Mac**: open `yt2md.dmg` and drag yt2md to Applications. The first time you open
  it, macOS blocks it, because it isn't signed with an Apple developer account.
  Open System Settings → Privacy & Security, scroll down and choose **Open Anyway**.
- **Windows**: unzip `yt2md-windows-x64.zip` somewhere like Documents, then open
  `yt2md.exe` in the folder. If Windows says it protected your PC, choose
  **More info**, then **Run anyway**.

Only do that for a copy from the links above. These are test versions; the Windows
one has only been checked on GitHub's build machines. To build the app yourself, see
[desktop/README.md](desktop/README.md).

### The command line

**macOS** — needs [Homebrew](https://brew.sh):

```bash
curl -fsSL https://raw.githubusercontent.com/jyouturner/youtube-to-markdown/main/install.sh | bash
```

**Windows 10/11** — uses winget (built into Windows; install "App
Installer" from the Microsoft Store if it's not on the box yet):

```powershell
irm https://raw.githubusercontent.com/jyouturner/youtube-to-markdown/main/install.ps1 | iex
```

The installer installs `ffmpeg`, `node`, and `uv` via your platform's
package manager if you don't already have them, then installs `yt2md`
itself. Re-run it any time to upgrade. ([See the Mac
script](install.sh) · [See the Windows script](install.ps1))

> **Windows note:** the Windows installer script is untested. If something
> breaks, please open an issue.

Then digest a video:

```bash
yt2md digest "https://youtu.be/..." --wait
```

### An API key

The app's Setup page, or your first digest in a terminal, asks for an API key.
Any one of these is enough:

| Provider | Get a key | A typical video |
| --- | --- | --- |
| Anthropic | [console.anthropic.com](https://console.anthropic.com/settings/keys) | ~$0.31 |
| OpenAI | [platform.openai.com](https://platform.openai.com/api-keys) | ~$0.63 |
| Google Gemini | [aistudio.google.com](https://aistudio.google.com/apikey) | ~$0.35 |

Those are December 2026 prices, without a slide deck; the app shows today's.
The provider bills you for what each video uses; a ChatGPT, Claude or
Gemini chat subscription doesn't cover it. With more than one key, choose
who writes your digests in Settings.

> **Set a spend cap first.** This app spends
> real money per video. Before your first digest, set a monthly spend
> limit in your provider's console
> (for Anthropic, [here](https://console.anthropic.com/settings/limits)) —
> it's the hard backstop nothing can exceed. See **Budget controls**
> below for the optional in-app budget gate on top of it.

---

## In the app

- **Library** — every video you've processed, with search and filters.
  Unread digests are marked.
- **Add** — paste a YouTube link or choose a recording. The whole pipeline
  runs in the background (5–10 minutes for a typical video).
- **Ask** — ask your library a question. The answer comes from what your
  videos said, with a numbered link to each passage it used. Finding the
  passages is free; the answer costs a cent or two, and nothing when no video
  mentions the subject.
- **Ideas** — keep a notebook of questions you keep coming back to. Press
  Find an idea and it researches one of them on the web for a few minutes,
  then shows one idea with its sources, a test and the best argument against
  it, or says it found nothing good enough. Needs an Anthropic key; a run is
  usually about $1.55 and never more than $2, and it never starts by itself.
- **Discover** — search YouTube and see the newest videos from your
  subscribed channels, each with a Digest button. Looking around is free.
- **Subscriptions** — add a YouTube channel (its URL or `@handle`). New videos
  get digested in the background while the app is running, every 6 hours
  unless you change it.
- **Activity** — what ran, what failed and what it cost.

A digest opens with tabs for its panel, takeaway, transcript, slides and audio.
A plus on a tab marks a part that isn't made yet; open it to see what it is, what
it costs, and a button to make it.

**Download** puts the parts you tick into one Markdown file, or copies them, so
you can use them in ChatGPT, Claude, NotebookLM or your notes. Slides (a
PowerPoint file) and audio (MP3) are separate files. All of them are named after
the video, like `<title> - slides.pptx`.

---

## From the command line

The same library is available from the shell, so cron or any script can drive
it too:

```bash
yt2md list --unread --since 2026-05-01 --json    # browse
yt2md read <video-id> --section takeaway --json  # read a slice
yt2md transcript <video-id>                      # the exact words
yt2md search "agent pricing" -k 5                # search
yt2md ask "what do they say about agent pricing?"  # an answer with its sources
yt2md ask "agent pricing" --sources              # only the passages (free)
yt2md idea questions --add "a question you keep returning to"
yt2md idea fields --add "a field you know well"   # private; used to link a question to problems solved elsewhere
yt2md idea run --dry-run                         # the steps and the most it can cost; calls nothing
yt2md idea run                                   # research one question on the web (Anthropic key; about $1.55, never over $2)
yt2md idea list                                  # ideas so far, and what you answered
yt2md digest "https://youtu.be/..." --wait       # ingest (blocking)
yt2md local recording.mp4                        # ingest your own recording
yt2md generate <video-id> slides                 # make a missing part
yt2md markdown <video-id> --parts digest,panel -o notes.md  # one file for other AI tools
yt2md watch add "https://youtube.com/@channel"   # subscribe
yt2md watch run                                  # check subscriptions once

yt2md topics                                     # taxonomy across library
yt2md list --topic ai-policy                     # filter by tag
yt2md list --saved                               # only digests you saved
yt2md retrofit-topics --dry-run                  # tag old digests
```

### Topic tags + curation

Each digest gets 2-5 topic tags from a Haiku call after generation
(reuses the existing taxonomy where possible, marks new tags so you can
spot vocabulary drift). In the app you can add your own tags, which are kept
separate and never overwritten, save the digests worth returning to, and
dismiss the ones you don't want to see.

Backfill the topic layer for existing digests:

```bash
yt2md retrofit-topics --dry-run     # see what would be tagged
yt2md retrofit-topics               # actually do it (~$0.001/digest)
```

---

## What it costs

You can see your actual spend on the app's **Activity** page —
today / 7d / 30d / all-time, plus per-run cost in the table. Every LLM
call gets logged with tokens and dollar estimate.

Rough numbers for a 25-minute slide-heavy tech talk with Anthropic's
recommended models (Sonnet 4.6 + Opus 4.7), at December 2026 prices:

| Step | What it does | Cost |
| --- | --- | --- |
| Digest | Topic segmentation | ~$0.06 |
| Panel discussion | Opus, multi-expert critique | ~$0.19 |
| Takeaway | Synthesis prose | ~$0.05 |
| **Total** | | **~$0.31** |
| Slide deck (optional) | Finds the slides, picks a frame per topic | ~$0.19 more |

OpenAI and Gemini follow the same pattern with their own prices. Only
Anthropic gets the 50% batch discount on subscribed channels.

Most cost goes to the panel, which uses each provider's strongest model.
Settings lists every model that can do the job with its price, so you can
swap in a cheaper one.

**Where prices come from.** yt2md reads the models and prices from the
providers' own pricing pages
([Anthropic](https://platform.claude.com/docs/en/about-claude/pricing),
[OpenAI](https://developers.openai.com/api/docs/pricing),
[Google](https://ai.google.dev/gemini-api/docs/pricing)) once a day while
the app is open, and weekly from the terminal. Settings shows the date of
the last read and has a **Check now** button. If a page can't be read, or
its prices look wrong, the last good ones stay in use and Settings says so.

**Saving mode** (off by default, in Settings under the models). New models
often cost less than the ones they replace. With saving mode on, yt2md moves
a job to a newer model of the same family when the whole job would be at
least 10% cheaper, and tells you what changed and roughly how much it saves.
It compares the cost of the job and not just the price per token, because
newer models can use more tokens for the same work. Models you picked
yourself are never changed, and turning it off goes back to the usual ones.

### Budget controls

Because this spends real money per call, set up at least the first of
these before your first digest:

1. **A spend cap at your provider (do this first — the hard backstop).**
   In its console (for example the
   [Anthropic Console](https://console.anthropic.com/settings/limits)),
   set a monthly spend limit. When you hit it, the API stops — nothing
   yt2md does can exceed it. This alone makes the app safe to run.
2. **The in-app budget gate (optional, for early warning).** yt2md can
   refuse to *start* a new digest once your month-to-date spend crosses
   a threshold — well before the Console cap. Configure in
   `~/yt2md/settings.json`: `budget_warn_usd` (default 15) warns,
   `budget_block_usd` (default 18) blocks new digests. A running digest
   is never interrupted.
3. **An Anthropic admin key (optional, unlocks #2's authoritative
   numbers).** Create an
   [Admin API key](https://console.anthropic.com/settings/admin-keys)
   (requires an organization) and add it to `~/yt2md/.env` as
   `ANTHROPIC_ADMIN_KEY=sk-ant-admin…`. With it, the budget gate reads
   your *real* billed month-to-date spend (not just the local estimate),
   and `yt2md refresh-pricing` also works out what you were actually
   charged per token. Without it, the gate falls back to the local usage
   log. OpenAI and Gemini spend
   always comes from the local log.

```bash
yt2md refresh-pricing      # read the providers' pricing pages now (free)
```

Tip: for clean per-app cost tracking, point yt2md's API key at a
dedicated Console **workspace** and set the spend cap on that workspace —
then its spend is isolated from your other API usage.

---

## Where your data lives

Everything stays on your machine, under `~/yt2md/`:

- `~/yt2md/.env` — your API keys (`ANTHROPIC_API_KEY`,
  `OPENAI_API_KEY`, `GEMINI_API_KEY`, and optionally `ANTHROPIC_ADMIN_KEY` for the budget gate)
- `~/yt2md/settings.json` — model preferences, language, cookies, budget thresholds
- `~/yt2md/model_catalog.json` — models and prices last read from the
  providers' pricing pages. To correct a price yourself, add it under
  `model_pricing` in `settings.json`
- `~/yt2md/model_changes.json` — which models are recommended now and when
  that changed
- `~/yt2md/pricing_cache.json` — rates worked out from your real Anthropic
  billing (only with an admin key)
- `~/yt2md/channels.txt` — your subscriptions
- `~/yt2md/digests/<video-id>/` — per-video artifacts:
  - `digest.md` — the reading
  - `panel.md` — the panel discussion
  - `takeaway.md` — the bottom-line synthesis
  - `<title> - slides.pptx` — the reconstructed deck
  - `<title> - digest.mp3` — the spoken version (also `panel`, `takeaway`)
  - `digest_images/` — frames embedded in the markdown
  - `downloads/` — cached video + transcript (used by regeneration; can
    be deleted to reclaim space)
- `~/yt2md/logs/` — job output and the LLM usage log (for the cost audit)
- `~/yt2md/library.db` — read-state and run history (SQLite)

Override the location by setting `YT2MD_DATA=/some/path` before launch.

---

## When things go wrong

- **"Sign in to confirm you're not a bot"** from YouTube. Set the
  cookies-from-browser option in Settings to whichever browser you're
  signed into YouTube on. yt-dlp will pass those cookies through.
- **A video has no captions and Whisper takes forever.** Whisper
  transcription on the local machine can take 5–10 minutes for a long
  video. The default model (`medium`) is a balance; pick `small` in
  Settings if you want faster (slightly less accurate) transcription.
- **Frame extraction is slow** (5+ minutes on a 25-minute video). This
  is normal for a slide-heavy talk — ffmpeg has to decode the whole
  video. The job runs in the background.
- **An artifact didn't generate.** The auto-pipeline catches transient
  failures (rate limits, network blips) and continues with the next
  step. Open the digest in the app; the missing artifact will show a
  Generate button. One click retries that step in the background. From a
  terminal, `yt2md generate <video-id> panel` does the same.
- **First run on a new channel doesn't backfill.** Only videos posted
  *after* you subscribe get digested. Add the video's own link for
  anything from before you subscribed.

---

## What this isn't

- **It's not a chat tool.** The reading-and-distillation pipeline is the
  product. For follow-up questions, paste a digest into the chat tool of
  your choice.
- **It's not a cloud service.** You install it locally because YouTube
  blocks datacenter IPs from downloading videos. Side benefit: your
  reading library never leaves your computer.
- **It's not for live videos.** Streams have to be finalized for
  yt-dlp to pull them.

---

## Build from source (developers)

If you want to modify the source instead of just running yt2md:

```bash
git clone https://github.com/jyouturner/youtube-to-markdown
cd youtube-to-markdown
./run.sh
```

`run.sh` checks ffmpeg, installs uv if missing, syncs dependencies and asks
for an API key. Then run commands from the checkout with `uv run yt2md …`;
edits to `youtube_to_markdown.py` take effect on the next command.

Uninstall the curl-bash install with `uv tool uninstall youtube-to-markdown`.

---

## Licence

yt2md is under the [GNU General Public License, version 3](LICENSE). That covers the
code, not the videos you digest or what their owners say about copying them. The
desktop app also contains other people's programs, listed with their licences and
source code in [THIRD-PARTY.md](desktop/packaging/THIRD-PARTY.md).
