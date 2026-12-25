#!/usr/bin/env bash
# One-command setup for youtube-to-markdown from a source checkout.
#
# Idempotent: safe to run again at any time. Steps that already passed are skipped.
#
# 1. Check ffmpeg/ffprobe (can't safely auto-install system tools)
# 2. Install uv if missing (with confirmation prompt)
# 3. uv sync (installs Python deps; no-op if already in sync)
# 4. Prompt for an Anthropic, OpenAI or Gemini API key if none is set
#    (saves to ~/yt2md/.env).
# 5. yt2md doctor (verifies the rest — Node 20+ for yt-dlp, YouTube cookies,
#    etc.). If anything blocks, print its output and bail.
# 6. Prints how to digest a video and how to build the Mac app.
#
# Usage:  ./run.sh

set -euo pipefail

cd "$(dirname "$0")"

bold()   { printf '\033[1m%s\033[0m\n' "$*"; }
green()  { printf '\033[32m%s\033[0m\n' "$*"; }
yellow() { printf '\033[33m%s\033[0m\n' "$*"; }
red()    { printf '\033[31m%s\033[0m\n' "$*"; }

bold "==> yt2md: setup"

# ---- 1. ffmpeg / ffprobe ----
missing_system=()
for tool in ffmpeg ffprobe; do
    command -v "$tool" >/dev/null 2>&1 || missing_system+=("$tool")
done
if [ ${#missing_system[@]} -gt 0 ]; then
    red "Missing system tools: ${missing_system[*]}"
    case "$(uname -s)" in
        Darwin) echo "  Install with: brew install ffmpeg" ;;
        Linux)  echo "  Install with: sudo apt install ffmpeg   (Debian/Ubuntu)"
                echo "             or: sudo dnf install ffmpeg   (Fedora)" ;;
        *)      echo "  Install from https://ffmpeg.org/download.html" ;;
    esac
    exit 1
fi
green "✓ ffmpeg + ffprobe"

# ---- 2. uv ----
if ! command -v uv >/dev/null 2>&1; then
    yellow "uv (Python toolchain) not found."
    read -r -p "Install uv now via the official installer? [y/N] " reply
    case "$reply" in
        [yY]|[yY][eE][sS])
            curl -LsSf https://astral.sh/uv/install.sh | sh
            export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
            ;;
        *)
            red "Install uv yourself, then re-run ./run.sh"
            echo "  See https://docs.astral.sh/uv/getting-started/installation/"
            exit 1
            ;;
    esac
fi
green "✓ uv ($(uv --version | awk '{print $2}'))"

# ---- 3. Python deps ----
bold "==> Syncing Python deps (uv sync — fast no-op if already in sync)"
uv sync

# ---- 4. Ensure API key (prompt + save on first run) ----
bold "==> Checking API key"
uv run python -c "
from youtube_to_markdown import load_env_files, ensure_api_key
load_env_files()
ensure_api_key()
"

# ---- 5. Doctor (Node, cookies, settings sanity) ----
bold "==> Running doctor"
if ! uv run yt2md doctor; then
    red "Doctor flagged blocking issues. Fix the items above, then re-run ./run.sh."
    echo
    echo "Common fixes:"
    echo "  • Node 20+ missing: brew install deno  (or  brew install node@20)"
    echo "  • API key missing: yt2md prompts on first interactive run, or add one of"
    echo "    these to ~/yt2md/.env yourself:"
    echo "      ANTHROPIC_API_KEY=…   OPENAI_API_KEY=…   GEMINI_API_KEY=…"
    exit 1
fi

# ---- 6. What to do next ----
bold "==> Ready"
echo "  Digest a video:     uv run yt2md digest \"https://youtu.be/…\" --wait"
echo "  Read it:            uv run yt2md read <video-id>"
echo "  Everything else:    uv run yt2md --help"
echo "  Build the Mac app:  see desktop/README.md"
