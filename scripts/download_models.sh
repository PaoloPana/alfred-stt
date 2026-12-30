#!/bin/bash
# Downloads the TinyASR models used by the default config.toml
set -eu

REVISION="c2e03f26442ab2e4b9e14c3919a85eede2f86d84"
BASE_URL="https://raw.githubusercontent.com/dkaraush/tinyasr/${REVISION}/models"

cd "$(dirname "$0")/../models"
sha256sum --check --status SHA256SUMS 2>/dev/null && exit 0
while read -r _ name; do
    curl --fail --location --output "$name" "${BASE_URL}/${name}"
done < SHA256SUMS
sha256sum --check SHA256SUMS
