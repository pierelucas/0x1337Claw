#!/usr/bin/env bash
set -euo pipefail
here=$(dirname "$(realpath "$0")")
if [[ ${1:-} == update ]]; then
    echo "The core updater installs upstream ZeroClaw. Rebuild the fork with branding/install.sh." >&2
    exit 2
fi
if [[ -t 2 && ( $# == 0 || ${1:-} == quickstart || ${1:-} == --help ) ]]; then
    cat "$here/banner.txt" >&2
fi
# Keep the distribution and the compatibility binary on the same path resolver.
# Limit forwarding to path overrides. Never duplicate tokens into child environments.
for suffix in CONFIG_DIR DATA_DIR WORKSPACE; do
    native="OX1337CLAW_$suffix"
    legacy="ZEROCLAW_$suffix"
    if [[ -v "$native" ]]; then
        export "$legacy=${!native}"
    elif [[ -v "$legacy" ]]; then
        printf 'Deprecated setting %s. Use %s instead.\n' "$legacy" "$native" >&2
    fi
done
exec "$here/ox1337claw" "$@"
