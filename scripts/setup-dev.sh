#!/usr/bin/env bash
# Checks the Linux and macOS development requirements of DQ9 Rust and prints, for each
# missing one, the install command of the detected package manager (apt-get or brew).
# Nothing is installed unless --apply is passed; --apply runs only the commands of what is
# missing, and a second run is a no-op once the environment is complete.
#
# Usage:
#   bash scripts/setup-dev.sh            # report and print the commands; exit 1 if one is missing
#   bash scripts/setup-dev.sh --apply    # run those commands (explicit; sudo may ask for a password)
#   bash scripts/setup-dev.sh --help
#
# Not covered, on purpose: the ROM (yours, never installed), Ghidra and melonDS (optional,
# Windows installer), and the Web driver's Playwright browser. Windows uses
# scripts/doctor.ps1; .devcontainer/ gives the same environment as a container.

set -o pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
APPLY=0
for arg in "$@"; do
    case "$arg" in
        --apply) APPLY=1 ;;
        -h | --help)
            sed -n '2,14p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            printf 'setup-dev: unknown argument: %s (use --apply or --help)\n' "$arg" >&2
            exit 2
            ;;
    esac
done

# A rustup installed by an earlier --apply is usable in this shell.
if [ -d "$HOME/.cargo/bin" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
fi

case "$(uname -s)" in
    Linux) OS=linux ;;
    Darwin) OS=macos ;;
    *)
        printf 'setup-dev: %s is not supported; Windows uses scripts/doctor.ps1\n' "$(uname -s)" >&2
        exit 2
        ;;
esac

PM=unknown
if [ "$OS" = linux ]; then
    command -v apt-get >/dev/null 2>&1 && PM=apt
else
    PM=brew
fi

missing=()
optional_missing=()
ok() { printf '  ok      %s\n' "$*"; }
warn() { printf '  warn    %s\n' "$*"; }
need() { missing+=("$1"); printf '  missing %s\n' "$2"; }

# The pinned channel, read from the same file rustup reads.
CHANNEL=$(sed -n 's/^channel[[:space:]]*=[[:space:]]*"\(.*\)"/\1/p' "$ROOT/rust-toolchain.toml")

printf 'DQ9 Rust development requirements (%s, %s)\n\n' "$OS" "$PM"

# --- compiler, pkg-config, ALSA ------------------------------------------------
if [ "$OS" = macos ]; then
    if xcode-select -p >/dev/null 2>&1 && command -v cc >/dev/null 2>&1; then
        ok 'build tools (Xcode command line tools)'
    else
        need cc 'build tools (Xcode command line tools)'
    fi
else
    if command -v cc >/dev/null 2>&1; then ok 'build tools (cc)'; else need cc 'build tools (cc)'; fi
fi

if command -v pkg-config >/dev/null 2>&1; then ok 'pkg-config'; else need pkg-config 'pkg-config'; fi

if [ "$OS" = linux ]; then
    # cpal's alsa-sys needs alsa.pc (CI installs libasound2-dev too).
    if pkg-config --exists alsa >/dev/null 2>&1; then
        ok 'ALSA headers (libasound2-dev)'
    else
        need alsa 'ALSA headers (libasound2-dev)'
    fi
fi

# --- PowerShell 7 --------------------------------------------------------------
if command -v pwsh >/dev/null 2>&1; then
    PWSH_MAJOR=$(pwsh -NoProfile -Command '$PSVersionTable.PSVersion.Major' 2>/dev/null | tr -d '[:space:]')
    if [ "${PWSH_MAJOR:-0}" -ge 7 ] 2>/dev/null; then
        ok "PowerShell 7 ($(pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()' 2>/dev/null))"
    else
        need powershell "PowerShell 7+ (found $PWSH_MAJOR)"
    fi
else
    need powershell 'PowerShell 7 (pwsh)'
fi

# --- Rust: rustup, the pinned toolchain, rustfmt/clippy, wasm -------------------
if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
    need rust 'Rust (rustup, cargo, rustc)'
else
    ok "Rust ($( (cd "$ROOT" && rustc --version) 2>/dev/null))"

    # rustup resolves rust-toolchain.toml from the repository directory.
    ACTUAL=$( (cd "$ROOT" && rustc --version) 2>/dev/null | awk '{print $2}')
    case "$ACTUAL" in
        "$CHANNEL"*) ok "pinned toolchain ($CHANNEL)" ;;
        *) need pin "pinned toolchain $CHANNEL (rustc reports ${ACTUAL:-nothing})" ;;
    esac

    if (cd "$ROOT" && rustup target list --installed 2>/dev/null) | grep -qx wasm32-unknown-unknown; then
        ok 'wasm32-unknown-unknown target'
    else
        need wasm 'wasm32-unknown-unknown target'
    fi

    COMPONENTS=$(cd "$ROOT" && rustup component list --installed 2>/dev/null)
    if printf '%s\n' "$COMPONENTS" | grep -q '^rustfmt' && printf '%s\n' "$COMPONENTS" | grep -q '^clippy'; then
        ok 'rustfmt and clippy'
    else
        need components 'rustfmt and clippy components'
    fi
fi

# --- Node (Web driver only) ----------------------------------------------------
if command -v node >/dev/null 2>&1; then
    NODE_MAJOR=$(node --version 2>/dev/null | sed 's/^v\([0-9]*\).*/\1/')
    if [ "${NODE_MAJOR:-0}" -ge 22 ] 2>/dev/null; then
        ok "Node $(node --version)"
    else
        optional_missing+=(node)
        warn "Node 22+ for the Web driver (found $(node --version); optional)"
    fi
else
    optional_missing+=(node)
    warn 'Node 22+ for the Web driver (optional)'
fi

# --- install commands ----------------------------------------------------------
# One shell line per missing item, so --apply can run exactly what it printed.
fix_for() {
    case "$1" in
        cc)
            if [ "$OS" = macos ]; then
                echo 'xcode-select --install'
            else
                echo 'sudo apt-get update && sudo apt-get install -y build-essential'
            fi
            ;;
        pkg-config)
            if [ "$PM" = brew ]; then echo 'brew install pkg-config'; else echo 'sudo apt-get install -y pkg-config'; fi
            ;;
        alsa) echo 'sudo apt-get install -y libasound2-dev' ;;
        powershell)
            if [ "$PM" = brew ]; then
                echo 'brew install --cask powershell'
            else
                echo 'curl -fsSL https://packages.microsoft.com/config/ubuntu/24.04/packages-microsoft-prod.deb -o /tmp/ms.deb && sudo dpkg -i /tmp/ms.deb && sudo apt-get update && sudo apt-get install -y powershell'
            fi
            ;;
        rust) echo 'curl --proto "=https" --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal' ;;
        pin) echo 'rustup show active-toolchain' ;;
        wasm) echo 'rustup target add wasm32-unknown-unknown' ;;
        components) echo 'rustup component add rustfmt clippy' ;;
        node)
            if [ "$PM" = brew ]; then
                echo 'brew install node'
            else
                echo 'curl -fsSL https://deb.nodesource.com/setup_22.x | sudo -E bash - && sudo apt-get install -y nodejs'
            fi
            ;;
    esac
}

if [ "$PM" = unknown ]; then
    printf '\nsetup-dev: no apt-get here; install the missing items with your package manager.\n'
fi

if [ "${#missing[@]}" -eq 0 ] && [ "${#optional_missing[@]}" -eq 0 ]; then
    printf '\nAll requirements are present. Next: pwsh ./scripts/verify.ps1 -Fast\n'
    exit 0
fi

if [ "${#missing[@]}" -gt 0 ]; then
    printf '\nInstall the missing requirements:\n'
    for id in "${missing[@]}"; do
        cmd=$(fix_for "$id")
        printf '  %s\n' "$cmd"
    done
else
    printf '\nEvery required item is present; only optional ones are missing.\n'
fi
for id in "${optional_missing[@]}"; do
    printf '  %s\n' "$(fix_for "$id")"
done

if [ "$APPLY" -eq 0 ]; then
    printf '\nNothing was installed. Re-run with --apply to run these commands.\n'
    [ "${#missing[@]}" -eq 0 ] && exit 0
    exit 1
fi

for id in "${missing[@]}" "${optional_missing[@]}"; do
    cmd=$(fix_for "$id")
    printf '\n+ %s\n' "$cmd"
    if ! (cd "$ROOT" && bash -c "$cmd"); then
        printf 'setup-dev: command failed: %s\n' "$cmd" >&2
        exit 1
    fi
done

printf '\nRe-checking the environment:\n'
exec bash "${BASH_SOURCE[0]}"
