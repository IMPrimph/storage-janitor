#!/usr/bin/env bash
# Bump the version across all three sources so a release stays consistent, then
# print the git steps that trigger the GitHub Actions release build.
set -euo pipefail

VERSION="${1:-}"
if [[ -z "$VERSION" ]]; then
  echo "Usage: ./scripts/release.sh <version>     e.g. ./scripts/release.sh 0.1.1"
  exit 1
fi
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Version must look like 0.1.1 (got: $VERSION)"
  exit 1
fi

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

# package.json — first "version": "..."
sed -i '' -E "s/(\"version\": \")[^\"]*\"/\1${VERSION}\"/" package.json
# src-tauri/tauri.conf.json — first "version": "..."
sed -i '' -E "s/(\"version\": \")[^\"]*\"/\1${VERSION}\"/" src-tauri/tauri.conf.json
# src-tauri/Cargo.toml — the [package] version (only line-start `version =`)
sed -i '' -E "s/^version = \".*\"/version = \"${VERSION}\"/" src-tauri/Cargo.toml

echo "✓ Bumped to v${VERSION} (package.json, tauri.conf.json, Cargo.toml)"
echo ""
echo "Next — you run git (the v-tag triggers the release build):"
echo "  git add -A && git commit -m \"release: v${VERSION}\""
echo "  git tag v${VERSION}"
echo "  git push && git push --tags"
