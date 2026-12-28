#!/usr/bin/env bash
set -euo pipefail

source_dir=${HIVE_SOURCE_DIR:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}
install_root=${HIVE_INSTALL_ROOT:-"${XDG_DATA_HOME:-$HOME/.local/share}/hive-swarm"}
bin_dir=${HIVE_BIN_DIR:-"$HOME/.local/bin"}
source_dir=$(cd "$source_dir" && pwd)

if [[ -z "$install_root" || "$install_root" == "/" ]]; then
    printf 'Refusing unsafe install root: %s\n' "$install_root" >&2
    exit 1
fi

for program in cargo node npm uv tar; do
    if ! command -v "$program" >/dev/null 2>&1; then
        printf 'Required program is missing: %s\n' "$program" >&2
        exit 1
    fi
done

node_version=$(node -p 'process.versions.node')
if [[ "$(printf '%s\n' '22.0.0' "$node_version" | sort -V | head -n 1)" != "22.0.0" ]]; then
    printf 'Node.js 22 or newer is required; found %s\n' "$node_version" >&2
    exit 1
fi

npm ci --prefix "$source_dir/crates/hive-desktop/ui"
npm run build --prefix "$source_dir/crates/hive-desktop/ui"
cargo build --manifest-path "$source_dir/Cargo.toml" --release -p hive-desktop --features custom-protocol

mkdir -p "$install_root/bin" "$bin_dir"
install -m 0755 "$source_dir/target/release/hive-desktop" "$install_root/bin/hive-swarm"
rm -rf "$install_root/sidecar"
mkdir -p "$install_root/sidecar"
tar -C "$source_dir/sidecar" \
    --exclude='./.venv' \
    --exclude='./.pytest_cache' \
    --exclude='__pycache__' \
    --exclude='.env' \
    --exclude='.env.*' \
    -cf - . | tar -C "$install_root/sidecar" -xf -
uv sync --project "$install_root/sidecar" --no-dev

launcher="$install_root/bin/hive-swarm"
if [[ -n "${IN_NIX_SHELL:-}" || -n "${NIX_SHELL:-}" || "${HIVE_NIX:-0}" == "1" ]]; then
    install -m 0644 "$source_dir/shell.nix" "$install_root/shell.nix"
    HIVE_RUNTIME_LAUNCHER="$install_root/bin/hive-swarm-nix" \
        HIVE_BINARY="$install_root/bin/hive-swarm" \
        "$source_dir/scripts/nix-capture-runtime.sh"
    launcher="$install_root/bin/hive-swarm-nix"
fi

for link in "$bin_dir/cattle-swarm" "$bin_dir/hive-swarm"; do
    if [[ -e "$link" || -L "$link" ]]; then
        current=$(readlink "$link" 2>/dev/null || true)
        if [[ "$current" != "$launcher" ]]; then
            printf 'Refusing to replace existing command: %s\n' "$link" >&2
            exit 1
        fi
    fi
    ln -sfn "$launcher" "$link"
done

printf 'Installed Cattle Swarm to %s\n' "$install_root"
printf 'Run: %s\n' "$bin_dir/cattle-swarm"
printf 'Legacy alias: %s\n' "$bin_dir/hive-swarm"
if [[ ":$PATH:" != *":$bin_dir:"* ]]; then
    printf 'Add %s to your PATH.\n' "$bin_dir"
fi
printf 'Configure Mistral or a local provider in Settings before planning a swarm.\n'
