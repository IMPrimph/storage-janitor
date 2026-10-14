#!/bin/sh
# Tells Bing and the other IndexNow search engines that the site's pages changed, so they re-read them soon.
# Run it only AFTER the new pages are live: the search engine fetches /<key>.txt from the site to check the key.
#   ./scripts/indexnow.sh
set -eu
cd "$(dirname "$0")/.."

host=$(grep -m1 '^BASE = ' scripts/build_website.py | cut -d'"' -f2 | sed 's|https://||')
key=$(grep -m1 '^INDEXNOW_KEY = ' scripts/build_website.py | cut -d'"' -f2)
urls=$(grep -o '<loc>[^<]*</loc>' website/sitemap.xml | sed 's|<loc>|"|; s|</loc>|"|' | paste -sd, -)

if ! curl -fsS "https://$host/$key.txt" | grep -q "$key"; then
  echo "https://$host/$key.txt is not live yet, so the notice would be refused. Deploy the site first." >&2
  exit 1
fi

curl -sS -o /dev/null -w "IndexNow answered %{http_code} (200 or 202 means accepted)\n" \
  -H "Content-Type: application/json; charset=utf-8" \
  -d "{\"host\":\"$host\",\"key\":\"$key\",\"keyLocation\":\"https://$host/$key.txt\",\"urlList\":[$urls]}" \
  https://api.indexnow.org/indexnow
