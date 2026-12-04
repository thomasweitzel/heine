#!/usr/bin/env bash

set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
revision="${1:-HEAD}"
destination="root@netcup:/var/www/starter.heine.rs/web/"

if (($# > 1)); then
  echo "usage: $0 [heine-revision]" >&2
  exit 2
fi

command -v minify >/dev/null || {
  echo "error: minify is required to deploy the starter site" >&2
  exit 1
}

commit="$(git -C "$repo_root" rev-parse --verify --end-of-options "$revision^{commit}")"
temporary="$(mktemp -d)"
trap 'rm -rf -- "$temporary"' EXIT

echo "Building starter site from Heine commit $commit"
git -C "$repo_root" archive "$commit" -- starter-site | tar -xf - -C "$temporary"
site_root="$temporary/starter-site"

replace_once() {
  local file="$1" pattern="$2" replacement="$3" count
  count="$( { grep -Eo -- "$pattern" "$file" || true; } | wc -l)"
  if [[ "$count" -ne 1 ]]; then
    echo "error: $file must contain exactly one match for: $pattern" >&2
    return 1
  fi
  sed -i -E "s|$pattern|$replacement|" "$file"
}

replace_once "$site_root/heine.toml" 'base_path = "/my-project/"' 'base_path = "/"'
replace_once "$site_root/heine.toml" 'origin = "https://example\.org"' 'origin = "https://starter.heine.rs"'
replace_once "$site_root/heine.toml" 'output_dir = "public/my-project"' 'output_dir = "public"'
replace_once "$site_root/deploy/robots.txt" 'https://example\.org/my-project/sitemap\.xml' 'https://starter.heine.rs/sitemap.xml'
replace_once "$site_root/citations/reading.csl" '<id>https://example\.org/heine/starter-reading</id>' '<id>https://starter.heine.rs/starter-reading</id>'

heine --root "$site_root"

find "$site_root/public" -type f -name '*.html' -print0 |
  xargs -0 --no-run-if-empty minify \
    --inplace                       \
    --quiet                         \
    --html-keep-document-tags       \
    --html-keep-end-tags

rsync                               \
  --archive                         \
  --delay-updates                   \
  --delete-delay                    \
  --exclude='/stats/'               \
  --exclude='/error/'               \
  --stats                           \
  --compress                        \
  --chown=web31:client1             \
  "$site_root/public/"              \
  "$destination"
