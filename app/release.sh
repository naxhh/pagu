#!/bin/bash
# Builds pagu and publishes it as a release. Every running pagu then updates itself.
# First set the new version in Cargo.toml and get it into main.
set -euo pipefail
cd "$(dirname "$0")"

git fetch -q
if [ -n "$(git status --porcelain)" ] || [ "$(git rev-parse HEAD)" != "$(git rev-parse origin/main)" ]; then
  echo "Release from a clean checkout of origin/main." >&2
  exit 1
fi

# Its own folder, because Windows cannot overwrite a pagu that is running from target/release.
cargo build --release --locked --target-dir target/publish
exe=target/publish/release/pagu.exe
version=$("$exe" --version)
fj -H TODO-your-forgejo-domain release create "v$version" --create-tag --branch main -r TODO-your-user/pagu --attach "$exe" --body "pagu $version"
echo "Released $version"
