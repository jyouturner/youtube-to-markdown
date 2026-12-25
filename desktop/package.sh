#!/bin/bash
# Builds dist/yt2md.app and dist/yt2md.dmg: the Rune app plus its own Python, ffmpeg,
# ffprobe and Deno. Everything is downloaded into build/; nothing is installed on this Mac.
#
#   ./package.sh                 ad-hoc signature; other Macs warn about it
#   APPLE_SIGN_IDENTITY="Developer ID Application: …" APPLE_NOTARY_PROFILE=… ./package.sh
#                                signed and notarized, for sharing
#   DIST=dist/new ./package.sh   build somewhere else, such as while dist/yt2md.app is open
set -euo pipefail
cd "$(dirname "$0")"
HERE=$PWD
BUILD=$HERE/build DIST=${DIST:-$HERE/dist}
PYTHON_VERSION=3.12.13
IDENTITY=${APPLE_SIGN_IDENTITY:--}
APP=$DIST/yt2md.app
ENGINE=$BUILD/engine

[ "$(uname -sm)" = "Darwin arm64" ] || { echo "This script builds on an Apple silicon Mac only." >&2; exit 1; }
[ -x .tools/bin/rune ] || { echo "The Rune command line tool is missing. README.md says how to add it." >&2; exit 1; }
say() { printf '\n== %s\n' "$*"; }
mkdir -p "$BUILD/downloads" "$DIST"

say "Tools"
rm -rf "$ENGINE"; mkdir -p "$ENGINE/bin"
while read -r name version sha url; do
  case $name in ''|\#*) continue ;; esac
  zip=$BUILD/downloads/$name-$version.zip
  [ -f "$zip" ] || { curl -fL --retry 3 -sS -o "$zip.part" "$url"; mv "$zip.part" "$zip"; }
  echo "$sha  $zip" | shasum -a 256 -c - >/dev/null || { echo "$name: the checksum doesn't match. Delete $zip and look into it." >&2; exit 1; }
  unzip -qo "$zip" "$name" -d "$ENGINE/bin"
  chmod 755 "$ENGINE/bin/$name"
  echo "$name $version"
done < packaging/tools.txt

say "Python $PYTHON_VERSION and the locked packages"
export UV_CACHE_DIR=$BUILD/uv-cache UV_PYTHON_INSTALL_DIR=$BUILD/python
uv python install --no-bin --quiet "cpython-$PYTHON_VERSION-macos-aarch64-none"
cp -R "$BUILD/python/cpython-$PYTHON_VERSION-macos-aarch64-none" "$ENGINE/python"
PY=$ENGINE/python/bin/python3.12
uv export --project .. --frozen --no-dev --no-emit-project --quiet --output-file "$BUILD/requirements.txt" >/dev/null
# --link-mode copy: signing rewrites these files, which must not reach uv's cache.
uv pip install --python "$PY" --break-system-packages --link-mode copy --require-hashes --quiet -r "$BUILD/requirements.txt"
lib=$ENGINE/python/lib/python3.12
rm -rf "$lib"/{test,idlelib,tkinter,turtledemo,ensurepip,config-*} "$lib"/site-packages/pip* \
       "$ENGINE/python/include" "$ENGINE/python/share" "$ENGINE"/python/lib/{tcl*,tk*,itcl*,thread*,libtcl*,libtk*} \
       "$lib"/lib-dynload/_tkinter*
# The rest of bin/ is launcher scripts with this Mac's paths in them.
find "$ENGINE/python/bin" -mindepth 1 ! -name python3.12 ! -name python3 -delete
cp ../youtube_to_markdown.py ../LICENSE packaging/THIRD-PARTY.md packaging/tools.txt "$ENGINE/"
# Compiled now, because nothing may be written inside a signed app later.
find "$ENGINE" -name __pycache__ -type d -prune -exec rm -rf {} +
install_name_tool -id @rpath/libpython3.12.dylib "$ENGINE/python/lib/libpython3.12.dylib" 2>/dev/null
# -s, the line above and the sed keep this Mac's folder names out of the app.
sed -i '' "s#$ENGINE/python#/install#g; s#$UV_PYTHON_INSTALL_DIR/[^/'\" ]*#/install#g" "$lib"/_sysconfigdata__*.py
"$PY" -m compileall -q -j 4 -s "$ENGINE" -p /engine --invalidation-mode unchecked-hash "$ENGINE/python/lib" || true

say "App"
rm -rf "$APP" "$BUILD/bundle"
export RUSTFLAGS="--remap-path-prefix=$HOME=/build ${RUSTFLAGS:-}"
.tools/bin/rune bundle --format app --sign-identity - -o "$BUILD/bundle"
ditto "$(find "$BUILD/bundle" -maxdepth 2 -name '*.app' -type d | head -1)" "$APP"
ditto "$ENGINE" "$APP/Contents/Resources/engine"

say "Signing, from the inside out"
sign() { codesign --force --sign "$IDENTITY" ${RUNTIME[@]+"${RUNTIME[@]}"} "$@"; }
RUNTIME=()
[ "$IDENTITY" = - ] || RUNTIME=(--options runtime --timestamp)
n=0
while IFS= read -r f; do
  case $(file -b "$f") in Mach-O*) ;; *) continue ;; esac
  # Deno compiles code while it runs, so it keeps the permissions it shipped with.
  sign --preserve-metadata=entitlements "$f" 2>/dev/null || { echo "Couldn't sign $f" >&2; exit 1; }
  n=$((n + 1))
done < <(find "$APP/Contents/Resources/engine" -type f \( -name '*.so' -o -name '*.dylib' -o -perm -100 \))
echo "$n engine files"
sign "$APP"
codesign --verify --deep --strict "$APP"

say "Disk image"
stage=$BUILD/dmg; rm -rf "$stage"; mkdir -p "$stage"
ditto "$APP" "$stage/yt2md.app"; ln -s /Applications "$stage/Applications"
rm -f "$DIST/yt2md.dmg"
hdiutil create -quiet -volname yt2md -srcfolder "$stage" -format UDZO "$DIST/yt2md.dmg"
rm -rf "$stage"

if [ -n "${APPLE_NOTARY_PROFILE:-}" ]; then
  say "Notarizing"
  codesign --force --sign "$IDENTITY" --timestamp "$DIST/yt2md.dmg"
  xcrun notarytool submit "$DIST/yt2md.dmg" --keychain-profile "$APPLE_NOTARY_PROFILE" --wait
  xcrun stapler staple "$DIST/yt2md.dmg"
elif [ "$IDENTITY" = - ]; then
  echo "Not signed with a Developer ID. Other Macs block it until "Open Anyway" is chosen."
fi
du -sh "$APP" "$DIST/yt2md.dmg"
