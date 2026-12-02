#!/usr/bin/env bash
# Builds the signed app and puts the download and the updater files on the website, in website/download/.
# Run after ./scripts/release.sh <version>; then commit and push, and Vercel serves them.
# Needs the updater key at ~/.tauri/storage-janitor-updater.key (passwordless; never commit it).
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
SITE="https://storage-janitor.vercel.app"
BUNDLE=target/release/bundle

TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/storage-janitor-updater.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  npm run tauri build -- --bundles app

# Tauri's own disk-image step drives Finder and fails headless, so the image is made with hdiutil.
STAGE=$(mktemp -d)
cp -R "$BUNDLE/macos/StorageJanitor.app" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
mkdir -p website/download
rm -f website/download/StorageJanitor.dmg website/download/StorageJanitor-*.app.tar.gz
hdiutil create -volname StorageJanitor -srcfolder "$STAGE" -ov -format UDZO website/download/StorageJanitor.dmg
rm -rf "$STAGE"

# The updater archive carries the version in its name, so a cached copy is never served for a newer one.
ARCHIVE="StorageJanitor-${VERSION}.app.tar.gz"
cp "$BUNDLE/macos/StorageJanitor.app.tar.gz" "website/download/$ARCHIVE"
VERSION="$VERSION" URL="$SITE/download/$ARCHIVE" SIGNATURE="$(cat "$BUNDLE/macos/StorageJanitor.app.tar.gz.sig")" \
  python3 -c '
import json, os, datetime
print(json.dumps({
    "version": os.environ["VERSION"],
    "notes": "StorageJanitor " + os.environ["VERSION"],
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64": {"signature": os.environ["SIGNATURE"], "url": os.environ["URL"]}},
}, indent=2))' > website/download/latest.json

echo "✓ website/download/: StorageJanitor.dmg, $ARCHIVE, latest.json (v$VERSION)"
