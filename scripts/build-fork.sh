#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
mkdir -p "$root/build"
stamp=$(mktemp -d "$root/build/stamp.XXXXXX")
bash "$root/scripts/build-version.sh" "$stamp"
export FORK_BUILD_STAMP="$stamp"
cargo build --manifest-path "$root/Cargo.toml" --release "$@"
