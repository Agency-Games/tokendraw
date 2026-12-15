#!/usr/bin/env bash
# Archive digests from the cargo-dist v0.34.0 GitHub release.
set -euo pipefail

host=${1:?expected a host triple}
case "$host" in
    x86_64-unknown-linux-gnu) sha=7fee44ff3ff71ed0064b32d4ec62fee6b58bd37c5887b12a86aedddc5af0c7b5 ;;
    aarch64-unknown-linux-gnu) sha=58efb33edf01342875bfd0c3ce2befa9d73075579ca1b3e5dd75b98c88f92e83 ;;
    x86_64-apple-darwin) sha=6aa89bb1e7c18f51ae8b148ce2fc6ab00ac46ed8173d4f2ed9afa12101218773 ;;
    aarch64-apple-darwin) sha=d1eec30e63eed23e5a5bd48fe96eae314799811bffca254ec1d2264638ba1890 ;;
    x86_64-pc-windows-msvc) sha=7bb53fbc998321f77a3bbb044084a52747c8ed041cf6d6a604802aa57b9c80c6 ;;
    *) echo "unsupported dist host: $host" >&2; exit 1 ;;
esac
version=$(sed -n 's/^cargo-dist-version = "\(.*\)"$/\1/p' dist-workspace.toml)
stem=cargo-dist-$host
archive=$stem.tar.xz
if [[ $host == *-windows-* ]]; then archive=$stem.zip; fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
curl --fail --silent --show-error --location --retry 3 -o "$archive" \
    "https://github.com/axodotdev/cargo-dist/releases/download/v$version/$archive"
if command -v sha256sum >/dev/null; then
    echo "$sha  $archive" | sha256sum -c -
else
    echo "$sha  $archive" | shasum -a 256 -c -
fi
mkdir -p "$HOME/.cargo/bin"
if [[ $archive == *.zip ]]; then
    # Git Bash's tar reads no zip files; the one Windows ships does.
    "$SYSTEMROOT/System32/tar.exe" -xf "$archive" dist.exe
    mv dist.exe "$HOME/.cargo/bin/"
else
    tar -xJf "$archive" -C "$HOME/.cargo/bin" --strip-components=1 "$stem/dist"
fi
