#!/usr/bin/env bash
# Installs Halid on a Mac from the latest GitHub release, or updates it (NFR-DIST-01, #182):
#
#   curl -fsSL https://raw.githubusercontent.com/halid-app/halid/main/install.sh | bash
#
# Options (after `bash -s --` when piped):
#   --version vX.Y.Z   that release instead of the latest
#   --no-open          don't open Halid when it's installed
#   --from <Halid.app> a build of your own instead of a release (`just install`): no download,
#                      the same checks and install
#   HALID_INSTALL_DIR=<dir> installs into <dir>/Halid.app instead of /Applications.
#
# Halid isn't notarized (there's no Apple Developer account): a dmg downloaded in a browser makes
# macOS ask once before it opens. This script downloads with curl, which doesn't mark the app as
# downloaded, so macOS doesn't ask. Instead it checks the app itself: its SHA-256 from the
# release's SHA256SUMS.txt, its signature, and that it's signed with Halid's own certificate (the
# requirement below), the same one every release is signed with. After this, Halid's updater keeps
# it up to date (Preferences → Check for updates).
#
# Needs only what comes with macOS: bash, curl, shasum, tar, ditto, plutil, codesign, osascript.
# A GitHub token (GITHUB_TOKEN, or the GitHub CLI's login) is used when there is one: for a private
# repository, and against the API's rate limit.
set -euo pipefail

OWNER="halid-app"
REPO="halid"
API="${HALID_RELEASES_API:-https://api.github.com}"
DEST="${HALID_INSTALL_DIR:-/Applications}"
APP="$DEST/Halid.app"
BUNDLE_ID="io.github.halid-app.halid"
ASSET="Halid.app.tar.gz"
# The designated requirement of every Halid release: its bundle ID and Halid's own certificate
# (`npm run signing:identity -- --requirement` in ui/). ui/scripts/build-app.mjs refuses to sign a
# build that doesn't meet it. A new certificate means a new line here, and every Mac asks again for
# what it allowed Halid.
REQUIREMENT='identifier "io.github.halid-app.halid" and certificate root = H"2902f9f2fa2a29c9db5ca42f5d33f27dfa00bec1"'

TAG="latest"
OPEN=1
FROM=""
while [ $# -gt 0 ]; do
  case "$1" in
    --version) TAG="$2"; shift 2 ;;
    --no-open) OPEN=0; shift ;;
    --from) FROM="${2%/}"; shift 2 ;;
    -h | --help) echo "usage: install.sh [--version vX.Y.Z | --from <Halid.app>] [--no-open]  (HALID_INSTALL_DIR=<dir> for another folder)"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

die() { echo "Halid wasn't installed: $*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || die "this script is for macOS. See https://github.com/halid-app/halid#install."
major="$(sw_vers -productVersion | cut -d. -f1)"
[ "$major" -ge 13 ] || die "Halid needs macOS 13 or later."
[ -n "$REQUIREMENT" ] || die "this script has no signing certificate to check Halid against yet."

if [ -n "$FROM" ]; then
  STAGED="$FROM"
  [ -d "$STAGED/Contents" ] || die "$FROM isn't an app."
  VERSION="$(plutil -extract CFBundleShortVersionString raw -o - "$STAGED/Contents/Info.plist" 2>/dev/null)" ||
    die "$FROM has no version."
else
  TOKEN="${GITHUB_TOKEN:-}"
  if [ -z "$TOKEN" ]; then
    for gh in "$(command -v gh 2>/dev/null || true)" /opt/homebrew/bin/gh /usr/local/bin/gh; do
      if [ -n "$gh" ] && [ -x "$gh" ]; then
        TOKEN="$("$gh" auth token 2>/dev/null || true)"
        [ -n "$TOKEN" ] && break
      fi
    done
  fi
  AUTH=(-H "X-GitHub-Api-Version: 2022-11-28")
  [ -n "$TOKEN" ] && AUTH+=(-H "Authorization: Bearer $TOKEN")

  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT

  # --- The release -------------------------------------------------------------
  if [ "$TAG" = latest ]; then
    URL="$API/repos/$OWNER/$REPO/releases/latest"
  else
    URL="$API/repos/$OWNER/$REPO/releases/tags/$TAG"
  fi
  curl -fsSL "${AUTH[@]}" -H "Accept: application/vnd.github+json" "$URL" -o "$TMP/release.json" ||
    die "couldn't read the release from GitHub. Check your connection, and try again later."
  TAG="$(plutil -extract tag_name raw -o - "$TMP/release.json")"
  VERSION="${TAG#v}"
  APP_URL=""
  SUMS_URL=""
  i=0
  while name="$(plutil -extract "assets.$i.name" raw -o - "$TMP/release.json" 2>/dev/null)"; do
    url="$(plutil -extract "assets.$i.url" raw -o - "$TMP/release.json")"
    [ "$name" = "$ASSET" ] && APP_URL="$url"
    [ "$name" = SHA256SUMS.txt ] && SUMS_URL="$url"
    i=$((i + 1))
  done
  [ -n "$APP_URL" ] && [ -n "$SUMS_URL" ] || die "release $TAG has no $ASSET with its SHA256SUMS.txt."

  # --- Download and check ------------------------------------------------------
  echo "Downloading Halid ${VERSION}…"
  fetch() { curl -fsSL "${AUTH[@]}" -H "Accept: application/octet-stream" "$1" -o "$2"; }
  fetch "$APP_URL" "$TMP/$ASSET" || die "the download failed. Try again."
  fetch "$SUMS_URL" "$TMP/SHA256SUMS.txt" || die "the download failed. Try again."
  EXPECTED="$(awk -v f="$ASSET" '$2 == f || $2 == "*" f {print $1; exit}' "$TMP/SHA256SUMS.txt")"
  ACTUAL="$(shasum -a 256 "$TMP/$ASSET" | awk '{print $1}')"
  [ -n "$EXPECTED" ] && [ "$EXPECTED" = "$ACTUAL" ] || die "the download doesn't match its checksum. Try again."

  mkdir "$TMP/unpacked"
  tar -xzf "$TMP/$ASSET" -C "$TMP/unpacked"
  STAGED="$TMP/unpacked/Halid.app"
  [ -d "$STAGED" ] || die "$ASSET holds no Halid.app."
fi
codesign --verify --deep --strict "$STAGED" 2>/dev/null || die "Halid.app's signature doesn't check."
# A signature alone proves little (an ad-hoc one checks too): the requirement holds only for an
# app signed with Halid's own certificate.
codesign --verify --deep --strict "-R=$REQUIREMENT" "$STAGED" 2>/dev/null ||
  die "Halid $VERSION isn't signed with Halid's certificate. ${FROM:+A build of your own needs the signing identity (docs/building.md, \"Signing on macOS\").}${FROM:-Please report it: https://github.com/halid-app/halid/issues}"
PLIST="$STAGED/Contents/Info.plist"
[ "$(plutil -extract CFBundleIdentifier raw -o - "$PLIST" 2>/dev/null)" = "$BUNDLE_ID" ] || die "${FROM:-the download for $TAG} isn't Halid."
[ "$(plutil -extract CFBundleShortVersionString raw -o - "$PLIST" 2>/dev/null)" = "$VERSION" ] ||
  die "the download for $TAG isn't Halid $VERSION."

# --- Install -----------------------------------------------------------------
mkdir -p "$DEST"
[ -w "$DEST" ] || die "$DEST can't be written to. Try HALID_INSTALL_DIR=~/Applications."
# Asked to quit, Halid saves everything first; an export under way makes it ask.
if osascript -e "application id \"$BUNDLE_ID\" is running" 2>/dev/null | grep -q true; then
  echo "Quitting Halid…"
  osascript -e "tell application id \"$BUNDLE_ID\" to quit" >/dev/null 2>&1 || true
  for _ in $(seq 1 20); do
    osascript -e "application id \"$BUNDLE_ID\" is running" 2>/dev/null | grep -q true || break
    sleep 0.5
  done
  ! osascript -e "application id \"$BUNDLE_ID\" is running" 2>/dev/null | grep -q true ||
    die "Halid is still open. Quit it (an export may be running), then run this again."
fi
NEW="$DEST/.Halid.app.new"
rm -rf "$NEW"
ditto "$STAGED" "$NEW"
rm -rf "$APP"
mv "$NEW" "$APP"
# Downloaded with curl and checked above: nothing for Gatekeeper to ask about.
xattr -cr "$APP"
echo "Installed Halid $VERSION in $DEST."
if [ "$OPEN" = 1 ]; then
  open "$APP"
fi
