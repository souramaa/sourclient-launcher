#!/usr/bin/env bash
# Build the Linux launcher as ONE AppImage - the Linux counterpart of package-portable.ps1 + package-msi.ps1.
# Builds and packages only: nothing is installed, published or uploaded.
#
# Run it on the OLDEST distro we support (Ubuntu 22.04 - WSL or a CI runner): an AppImage only runs where the
# glibc is at least the one it was built against, so building on 22.04 is what lets it start on 22.04, Debian 12,
# Mint 21, Fedora, Arch and the Steam Deck alike. Tauri's bundler pulls WebKitGTK and its helpers into the image,
# so nothing has to be installed on the player's side.
#
#   <out>/SourClient-<version>-x86_64.AppImage
#   inside it: usr/bin/SourClient (the shell)  +  usr/lib/SourClient/bundled-mods/ (core mod etc.)
#
# The name SourClient and the AppImage are what install.rs reads as "the shipped launcher" (real home), so
# RUNNING THE RESULT USES THE REAL ~/.sourclient - test it with SOUR_HELPER_HOME set to a scratch folder.
#
#   ./launcher-rs/package-appimage.sh [out-dir] [bundled-mods-dir]
#
# Needs (Ubuntu 22.04): build-essential curl wget file pkg-config libssl-dev libwebkit2gtk-4.1-dev libxdo-dev
# libayatana-appindicator3-dev librsvg2-dev, rustup, and FUSE-less is fine (linuxdeploy is run extracted).
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(dirname "$here")"
out="${1:-$repo/dist/linux}"
# A git worktree's bundled-mods has no jars (gitignored): default to the main working tree's, as package-portable.ps1 does.
# In WSL a Windows-made worktree's .git file names a C:/ path git cannot follow; then fall back to this checkout.
common="$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" || common="$repo/.git"
main_root="$(dirname "$common")"
bundled="${2:-$main_root/bundled-mods}"

version="$(grep -m1 -oP '"version":\s*"\K[^"]+' "$here/tauri.conf.json")"
if [[ -z "$version" ]]; then
    echo "no version in tauri.conf.json" >&2
    exit 1
fi
if [[ ! -d "$bundled" ]]; then
    echo "No $bundled - the package would have no core mod and could not launch a game" >&2
    exit 1
fi

# The 1.8.9 Vulkan Renderer on Linux: its library, natives/libsourvk.so, rides INSIDE the core mod jar
# (game-side/vulkan-189/build-linux.sh --install puts it in the jar's resources), so this AppImage carries it through
# bundled-mods with nothing of its own to copy. A core jar built without it is not an error - the setting is simply
# not offered on Linux - but say so, because it is invisible otherwise.
core_jar="$bundled/sour-forge-1.8.9/core/SourClient-1.8.9.jar"
if [[ -f "$core_jar" ]]; then
    if python3 -c 'import sys, zipfile; sys.exit(0 if "natives/libsourvk.so" in zipfile.ZipFile(sys.argv[1]).namelist() else 1)' "$core_jar"; then
        echo "1.8.9 core jar carries natives/libsourvk.so: the Vulkan Renderer is offered on Linux"
    else
        echo "WARNING: $core_jar has no natives/libsourvk.so - the 1.8.9 Vulkan Renderer will NOT be offered on Linux" >&2
        echo "         (game-side/vulkan-189/build-linux.sh <out> --install, then rebuild the mod jar)" >&2
    fi
fi

source "$HOME/.cargo/env" 2>/dev/null || true
if ! cargo tauri --version >/dev/null 2>&1; then
    cargo install tauri-cli --version '^2' --locked
fi

# 1.12.2 and 1.20.1 are developer-only test builds and 26.3 is a beta from the server (betajar.rs): package a copy without them.
ship="$(mktemp -d)"
cp -r "$bundled/." "$ship/"
rm -rf "$ship/sour-forge-1.12.2" "$ship/sour-forge-1.20.1" "$ship/sour-fabric-26.3"

# Resources are added for this build only, from wherever bundled-mods lives, so tauri.conf.json stays the
# Windows build's untouched. The bundler copies them to usr/lib/SourClient/bundled-mods.
extra="$(mktemp)"
tools="$(mktemp -d)"
trap 'rm -rf "$extra" "$tools" "$ship"' EXIT

# What a game cannot START without ships inside (launcher-rs linuxtools.rs copies it beside the data and puts it at
# the END of the game's PATH). Today: xrandr - LWJGL 2 (1.8.9) runs it for the screen modes and dies without it,
# and minimal / Wayland-first installs lack it. The program plus its three small X libraries (libX11 itself is
# needed by the game anyway), behind a wrapper so only xrandr ever sees them. Licences (MIT/X11) go along.
mkdir -p "$tools/bin" "$tools/libexec" "$tools/lib" "$tools/licenses"
xr="$(command -v xrandr)" || { echo "No xrandr on the build machine: sudo apt install x11-xserver-utils" >&2; exit 1; }
cp "$xr" "$tools/libexec/xrandr"
for lib in libXrandr.so.2 libXrender.so.1 libXext.so.6; do
    src="$(ldconfig -p | awk -v l="$lib" '$1 == l && /x86-64/ { print $NF; exit }')"
    [[ -n "$src" ]] || { echo "No $lib on the build machine" >&2; exit 1; }
    cp -L "$src" "$tools/lib/$lib"
done
for pkg in x11-xserver-utils libxrandr2 libxrender1 libxext6; do
    [[ -f "/usr/share/doc/$pkg/copyright" ]] && cp "/usr/share/doc/$pkg/copyright" "$tools/licenses/$pkg.txt"
done
cat > "$tools/bin/xrandr" <<'WRAP'
#!/bin/sh
# Sour Client's own xrandr (Minecraft 1.8.9 runs it to list screen modes). Its X libraries sit in ../lib.
# Shell built-ins only: this must work whatever PATH the game was given. $0 is the full path when found via PATH.
here="${0%/*}"; [ "$here" = "$0" ] && here=.
LD_LIBRARY_PATH="$here/../lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" exec "$here/../libexec/xrandr" "$@"
WRAP
chmod 755 "$tools/bin/xrandr" "$tools/libexec/xrandr"

printf '{"bundle":{"resources":{"%s/":"bundled-mods/","%s/":"linux-tools/"}}}\n' "$ship" "$tools" > "$extra"

cd "$here"
# linuxdeploy is itself an AppImage; extracted, it needs no FUSE (WSL and most CI runners have none).
export APPIMAGE_EXTRACT_AND_RUN=1
# A low priority and a few jobs, so a running game is not starved.
# DEBUG=1: a debug-profile AppImage, named -debug, for TESTS ONLY - its updater also accepts a local
# http://127.0.0.1 manifest (update.rs secure_url), which is what the self-update test serves. Never publish one.
profile=release; flag=(); suffix=""
if [[ "${DEBUG:-0}" == "1" ]]; then profile=debug; flag=(--debug); suffix="-debug"; fi
# `cargo tauri build` checks frontendDist (webui-dist, gitignored) BEFORE build.rs gets to stage it, so a fresh
# checkout or worktree failed with "Unable to find your web assets". Stage it the same way build.rs does
# (webui/* plus fonts, brand, backgrounds beside it); build.rs then re-stages it from the same files.
res="$repo/src/main/resources"
rm -rf "$here/webui-dist"
mkdir -p "$here/webui-dist"
cp -r "$res/webui/." "$here/webui-dist/"
for d in fonts brand backgrounds; do cp -r "$res/$d" "$here/webui-dist/$d"; done

nice -n 15 cargo tauri build "${flag[@]}" --bundles appimage --config "$extra" -- -j "${JOBS:-4}"

built="$(ls -t "${CARGO_TARGET_DIR:-target}"/$profile/bundle/appimage/*.AppImage | head -1)"
mkdir -p "$out"
final="$out/SourClient-$version-x86_64$suffix.AppImage"
cp "$built" "$final"
chmod 755 "$final"
sha="$(sha256sum "$final" | cut -d' ' -f1)"
size="$(du -m "$final" | cut -f1)"
echo "AppImage $version: $final (${size} MB, sha256 $sha)"
