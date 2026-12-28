#!/usr/bin/env bash
set -euo pipefail

version_at_least() {
    [[ "$(printf '%s\n' "$2" "$1" | sort -V | head -n 1)" == "$2" ]]
}

work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT

if [[ "${HIVE_SKIP_SYSTEM_DEPS:-0}" != "1" ]]; then
    if ! command -v apt-get >/dev/null 2>&1; then
        printf 'install-debian.sh requires Debian or Ubuntu with apt-get\n' >&2
        exit 1
    fi
    if ((EUID == 0)); then
        elevate=()
    else
        elevate=(sudo)
    fi
    "${elevate[@]}" apt-get update
    "${elevate[@]}" apt-get install -y --no-install-recommends \
        ca-certificates curl git xz-utils \
        pkg-config build-essential libglib2.0-dev libgtk-3-dev \
        libwebkit2gtk-4.1-dev libsoup-3.0-dev \
        libjavascriptcoregtk-4.1-dev libayatana-appindicator3-dev \
        librsvg2-dev libxdo-dev libssl-dev libdbus-1-dev

    export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
    rust_version=0
    if command -v rustc >/dev/null 2>&1; then
        rust_version=$(rustc --version | awk '{print $2}')
    fi
    if ! version_at_least "$rust_version" '1.88.0'; then
        if command -v rustup >/dev/null 2>&1; then
            rustup toolchain install stable --profile minimal
            rustup default stable
        else
            curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | \
                sh -s -- -y --profile minimal --default-toolchain stable
        fi
    fi

    if ! command -v uv >/dev/null 2>&1; then
        curl -LsSf https://astral.sh/uv/install.sh | sh
    fi

    node_version=0
    if command -v node >/dev/null 2>&1; then
        node_version=$(node -p 'process.versions.node')
    fi
    if ! version_at_least "$node_version" '22.0.0'; then
        node_release=${HIVE_NODE_VERSION:-22.24.0}
        case $(uname -m) in
            x86_64) node_arch=x64 ;;
            aarch64) node_arch=arm64 ;;
            *)
                printf 'Unsupported Node.js architecture: %s\n' "$(uname -m)" >&2
                exit 1
                ;;
        esac
        node_archive="node-v${node_release}-linux-${node_arch}.tar.xz"
        curl -fsSL "https://nodejs.org/dist/v${node_release}/${node_archive}" \
            -o "$work_dir/$node_archive"
        curl -fsSL "https://nodejs.org/dist/v${node_release}/SHASUMS256.txt" \
            -o "$work_dir/SHASUMS256.txt"
        expected=$(awk -v archive="$node_archive" '$2 == archive {print $1}' "$work_dir/SHASUMS256.txt")
        if [[ -z "$expected" ]]; then
            printf 'Node.js checksum was not found for %s\n' "$node_archive" >&2
            exit 1
        fi
        printf '%s  %s\n' "$expected" "$work_dir/$node_archive" | sha256sum -c -
        tar -xJf "$work_dir/$node_archive" -C "$work_dir"
        export PATH="$work_dir/node-v${node_release}-linux-${node_arch}/bin:$PATH"
    fi
fi

source_dir=${HIVE_SOURCE_DIR:-}
if [[ -z "$source_dir" ]]; then
    git clone --depth 1 --branch "${HIVE_REPO_REF:-main}" \
        "${HIVE_REPO_URL:-https://github.com/glalagladi/hive-swarm.git}" \
        "$work_dir/source"
    source_dir="$work_dir/source"
fi

HIVE_SOURCE_DIR="$source_dir" "$source_dir/scripts/install.sh"
