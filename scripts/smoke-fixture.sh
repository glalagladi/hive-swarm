#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
mode=${1:-smoke}
work=$(mktemp -d "${TMPDIR:-/tmp}/hive-fixture.XXXXXX")
repo="$work/repo"
mkdir -p "$repo"
cp -R "$root/fixtures/task-tracker/." "$repo/"
rm -rf "$repo/target" "$repo/.hive"
git -C "$repo" init -b main
git -C "$repo" config user.name "Hive Fixture"
git -C "$repo" config user.email "fixture@localhost"
git -C "$repo" add -- Cargo.toml SPEC.md hive-plan.json crates
if [ -f "$repo/Cargo.lock" ]; then
    git -C "$repo" add -- Cargo.lock
fi
git -C "$repo" commit -m "Fixture baseline"

if [ "$mode" = "plan" ]; then
    task=$(cat "$repo/SPEC.md")
    cargo run --quiet --manifest-path "$root/Cargo.toml" --package hive-cli -- \
        --repo "$repo" \
        --state "$work/hive.db" \
        --sidecar-dir "$root/sidecar" \
        plan --task "$task" > "$work/plan.json"
    cat "$work/plan.json"
    printf 'Plan file: %s\nFixture repository: %s\n' "$work/plan.json" "$repo" >&2
elif [ "$mode" = "smoke" ]; then
    cargo run --quiet --manifest-path "$root/Cargo.toml" --package hive-cli -- \
        --repo "$repo" \
        --state "$work/hive.db" \
        --sidecar-dir "$root/sidecar" \
        smoke --plan "$repo/hive-plan.json"
    printf 'Fixture repository: %s\n' "$repo" >&2
elif [ "$mode" = "lifecycle" ]; then
    cargo run --quiet --manifest-path "$root/Cargo.toml" --package hive-cli -- \
        --repo "$repo" \
        --state "$work/hive.db" \
        --sidecar-dir "$root/sidecar" \
        lifecycle --timeout 120
    printf 'Fixture repository: %s\n' "$repo" >&2
else
    printf 'Usage: %s [plan|smoke|lifecycle]\n' "$0" >&2
    exit 2
fi
