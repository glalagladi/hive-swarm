#!/usr/bin/env bash
set -euo pipefail

source=${BASH_SOURCE[0]}
while [[ -L "$source" ]]; do
    directory=$(cd -P "$(dirname "$source")" && pwd)
    target=$(readlink "$source")
    if [[ "$target" == /* ]]; then
        source=$target
    else
        source="$directory/$target"
    fi
done
prefix=$(cd -P "$(dirname "$source")/.." && pwd)
exec nix-shell "$prefix/shell.nix" --run "\"$prefix/bin/hive-swarm\""
