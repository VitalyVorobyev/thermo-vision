#!/usr/bin/env bash
# Puts the book and the page into target/site, as they are published, and tests the page there.
# The gates `web` and `book` have built both.
set -euo pipefail
cd "$(dirname "$0")/.."

site=target/site
rm -rf "$site"
mkdir -p "$site/thermo-vision"
cp -R book/book/. "$site/thermo-vision"
cp -R web/dist "$site/thermo-vision/studio"

PORT="${PORT:-5182}"
python3 -m http.server --directory "$site" "$PORT" >/dev/null 2>&1 &
server=$!
trap 'kill $server' EXIT
page="http://localhost:$PORT/thermo-vision/studio/"
curl --silent --fail --retry 20 --retry-connrefused --retry-delay 1 --output /dev/null "$page"
cd web
PROGRAM="${PROGRAM:-$PWD/../target/debug/thermo-vision}" PAGE="$page" bun run test:browser
