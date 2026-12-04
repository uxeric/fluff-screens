#!/usr/bin/env bash
# fluff installer: builds `fluff` from source and installs it for the current user.
# Run it again to update.
#
#   ./install.sh                 # from a checkout: builds that checkout
#   curl -fsSL https://raw.githubusercontent.com/uxeric/fluff-screens/HEAD/install.sh | bash
#   ./install.sh --force         # rebuild even when the installed fluff is up to date
#   ./install.sh --uninstall     # removes fluff
#
# Settings (environment variables):
#   FLUFF_REPO        git URL to clone          (default: https://github.com/uxeric/fluff-screens.git)
#   FLUFF_REF         branch or tag to build    (default: the repo's default branch)
#   FLUFF_PREFIX      install prefix            (default: ~/.local, so fluff goes in ~/.local/bin)
#   FLUFF_SOURCE_DIR  build this directory instead of cloning
#   FLUFF_YES=1       answer yes to prompts (e.g. installing Rust)
#   FLUFF_NO_OMARCHY=1  skip the Omarchy integration (app launcher, Omarchy's Rust installer)

set -euo pipefail

REPO="${FLUFF_REPO:-https://github.com/uxeric/fluff-screens.git}"
REF="${FLUFF_REF:-}"
PREFIX="${FLUFF_PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/fluff"
MIN_RUST="1.88"
LAUNCHER_NAME="fluff"
LAUNCHER_ICON="preferences-desktop-screensaver"
STAMP="$DATA_DIR/installed-rev"
FORCE=0

if [[ -t 1 && -z "${NO_COLOR:-}" ]]; then
    RED=$'\e[38;2;255;42;28m' EMBER=$'\e[38;2;176;18;12m' HOT=$'\e[38;2;255;214;194m'
    GHOST=$'\e[38;2;120;70;66m' BOLD=$'\e[1m' RESET=$'\e[0m'
else
    RED="" EMBER="" HOT="" GHOST="" BOLD="" RESET=""
fi

step() { printf '%s›%s %s\n' "$RED" "$RESET" "$*"; }
ok() { printf '  %s✓%s %s\n' "$HOT" "$RESET" "$*"; }
warn() { printf '  %s!%s %s\n' "$RED" "$RESET" "$*" >&2; }
die() { printf '%s✗ %s%s\n' "$RED" "$*" "$RESET" >&2; exit 1; }

# The skull, three eyes and all, in scanlines.
banner() {
    printf '\n'
    printf '   %s▄▄▀▀▀▀▀▀▀▄▄%s\n' "$EMBER" "$RESET"
    printf '  %s▀▀▀▀▀%s▄█▄%s▀▀▀▀▀%s\n' "$RED" "$HOT" "$RED" "$RESET"
    printf '  %s▀▀%s▄█▄%s▀▀▀%s▄█▄%s▀%s\n' "$RED" "$HOT" "$RED" "$HOT" "$RED" "$RESET"
    printf '   %s▀▀▀ %s▀▄▀%s ▀▀▀%s\n' "$EMBER" "$RED" "$EMBER" "$RESET"
    printf '     %s█ █ █ █%s\n\n' "$RED" "$RESET"
    printf '  %sfluff · installer%s\n\n' "$GHOST" "$RESET"
}

confirm() {
    [[ "${FLUFF_YES:-}" == 1 ]] && return 0
    local answer=""
    { exec 3< /dev/tty; } 2> /dev/null || return 1
    printf '  %s?%s %s [y/N] ' "$RED" "$RESET" "$1" 2> /dev/null > /dev/tty
    read -r answer <&3 || true
    exec 3<&-
    [[ "$answer" == [yY]* ]]
}

is_omarchy() {
    [[ -z "${FLUFF_NO_OMARCHY:-}" ]] && command -v omarchy-tui-install > /dev/null
}

version_at_least() {
    [[ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" == "$2" ]]
}

ensure_rust() {
    if ! command -v cargo > /dev/null && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
        export PATH="$HOME/.cargo/bin:$PATH"
    fi
    if command -v cargo > /dev/null; then
        local have
        have="$(rustc --version | awk '{print $2}')"
        version_at_least "$have" "$MIN_RUST" || die "fluff needs Rust $MIN_RUST or newer (found $have). Run: rustup update"
        ok "Rust $have"
        return
    fi
    warn "Rust is not installed."
    if is_omarchy && command -v omarchy-install-dev-env > /dev/null; then
        confirm "Install Rust the Omarchy way (omarchy-install-dev-env rust)?" \
            || die "Install Rust ($MIN_RUST+) and run this again."
        omarchy-install-dev-env rust
        export PATH="$HOME/.cargo/bin:$PATH"
    elif command -v pacman > /dev/null; then
        confirm "Install Rust with pacman (sudo pacman -S --needed rust)?" \
            || die "Install Rust ($MIN_RUST+) and run this again."
        sudo pacman -S --needed --noconfirm rust
    else
        confirm "Install Rust with rustup (https://rustup.rs)?" \
            || die "Install Rust ($MIN_RUST+) and run this again."
        curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
        export PATH="$HOME/.cargo/bin:$PATH"
    fi
    command -v cargo > /dev/null || die "Rust was installed but cargo is not on PATH. Open a new shell and run this again."
    ok "Rust $(rustc --version | awk '{print $2}')"
}

ensure_cc() {
    if command -v cc > /dev/null; then
        return
    fi
    die "Rust needs a C linker to finish the build. Install one with: sudo pacman -S base-devel"
}

is_checkout() {
    [[ -f "$1/Cargo.toml" ]] && grep -q '^name = "fluff-screens"' "$1/Cargo.toml"
}

find_source() {
    if [[ -n "${FLUFF_SOURCE_DIR:-}" ]]; then
        is_checkout "$FLUFF_SOURCE_DIR" || die "FLUFF_SOURCE_DIR=$FLUFF_SOURCE_DIR is not a fluff-screens checkout."
        SOURCE="$FLUFF_SOURCE_DIR"
        ok "building $SOURCE"
        return
    fi
    local here=""
    if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
        here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    fi
    if [[ -n "$here" ]] && is_checkout "$here"; then
        SOURCE="$here"
        ok "building this checkout ($SOURCE)"
        return
    fi
    command -v git > /dev/null || die "git is needed to download fluff. Install git and run this again."
    SOURCE="$DATA_DIR/src"
    if [[ -d "$SOURCE/.git" ]]; then
        git -C "$SOURCE" fetch --quiet --depth 1 origin "${REF:-HEAD}" || die "Could not update $SOURCE from $REPO."
        git -C "$SOURCE" checkout --quiet --force FETCH_HEAD
        ok "updated $SOURCE (${REF:-default branch})"
    else
        mkdir -p "$DATA_DIR"
        local branch=()
        [[ -n "$REF" ]] && branch=(--branch "$REF")
        git clone --quiet --depth 1 "${branch[@]}" "$REPO" "$SOURCE" \
            || die "Could not clone $REPO${REF:+ ($REF)}. Set FLUFF_REPO (or FLUFF_REF) to the right value."
        ok "downloaded $REPO (${REF:-default branch})"
    fi
}

launcher_entry() {
    printf '%s/.local/share/applications/%s.desktop' "$HOME" "$1"
}

add_to_omarchy() {
    if omarchy-tui-install "$LAUNCHER_NAME" "$BIN_DIR/fluff" tile "$LAUNCHER_ICON" > /dev/null; then
        local entry
        entry="$(launcher_entry "$LAUNCHER_NAME")"
        sed -i "s/^Comment=.*/Comment=Full-screen terminal scenes, shuffled/" "$entry"
        grep -q '^Keywords=' "$entry" || printf 'Keywords=fluff;screensaver;skull;fleet;market;pipeline;quarantine;netboot;ledger;stages;hydraulics;vault;kiosk;store;terminal;scene;\n' >> "$entry"
        ok "added fluff to the Omarchy app launcher (Super+Space, then type fluff)"
    else
        warn "could not add the app launcher entry; fluff itself is installed"
    fi
}

remove_from_omarchy() {
    [[ -e "$(launcher_entry "$LAUNCHER_NAME")" ]] || return 0
    if command -v omarchy-tui-remove > /dev/null; then
        OMARCHY_REMOVE_NOTIFY=false omarchy-tui-remove "$LAUNCHER_NAME" > /dev/null
    else
        rm -f "$(launcher_entry "$LAUNCHER_NAME")"
    fi
    ok "removed fluff from the Omarchy app launcher"
}

check_path() {
    case ":$PATH:" in
        *":$BIN_DIR:"*) ;;
        *)
            warn "$BIN_DIR is not on your PATH. Add this to your shell's rc file:"
            printf '      export PATH="%s:$PATH"\n' "$BIN_DIR" >&2
            return
            ;;
    esac
    local found
    found="$(command -v fluff || true)"
    if [[ -n "$found" && "$found" != "$BIN_DIR/fluff" ]]; then
        warn "another fluff comes first on your PATH: $found"
        warn "Put $BIN_DIR earlier in PATH, or run $BIN_DIR/fluff."
    fi
}

# The installed revision, so a re-run can skip an unchanged build. A checkout with
# uncommitted changes has no revision and always rebuilds.
source_rev() {
    git -C "$SOURCE" rev-parse --is-inside-work-tree > /dev/null 2>&1 || return 0
    [[ -z "$(git -C "$SOURCE" status --porcelain --untracked-files=no 2> /dev/null)" ]] || return 0
    git -C "$SOURCE" rev-parse --short HEAD 2> /dev/null || true
}

finish() {
    if is_omarchy; then
        add_to_omarchy
    fi
    check_path
    printf '\n  %s%s%s%s run %s%sfluff%s to start, or %s%sfluff --help%s for the options.\n\n' \
        "$HOT" "$BOLD" "$1" "$RESET" "$RED" "$BOLD" "$RESET" "$RED" "$BOLD" "$RESET"
}

install_fluff() {
    banner
    if is_omarchy; then
        ok "Omarchy $(omarchy-version 2> /dev/null || true) detected: installing the Omarchy way"
    fi
    step "checking the toolchain"
    ensure_rust
    step "getting the source"
    find_source
    local rev old=""
    rev="$(source_rev)"
    if [[ -x "$BIN_DIR/fluff" ]]; then
        [[ -f "$STAMP" ]] && old="$(< "$STAMP")"
        if [[ -n "$rev" && "$rev" == "$old" && "$FORCE" != 1 ]]; then
            ok "fluff $rev is already installed and up to date (--force rebuilds it anyway)"
            finish "nothing to do."
            return
        fi
        step "updating fluff ${old:-(earlier build)} → ${rev:-local build}"
    else
        step "installing fluff ${rev:-(local build)}"
    fi
    step "compiling (this takes a minute the first time)"
    ensure_cc
    (cd "$SOURCE" && cargo build --release --locked --quiet) || die "The build failed. The compiler output above says why."
    ok "built target/release/fluff"
    step "installing"
    install -Dm755 "$SOURCE/target/release/fluff" "$BIN_DIR/fluff"
    ok "installed $BIN_DIR/fluff"
    mkdir -p "$DATA_DIR"
    if [[ -n "$rev" ]]; then
        printf '%s\n' "$rev" > "$STAMP"
    else
        rm -f "$STAMP"
    fi
    finish "installed."
}

uninstall_fluff() {
    step "uninstalling"
    if [[ -e "$BIN_DIR/fluff" ]]; then
        rm -f "$BIN_DIR/fluff"
        ok "removed $BIN_DIR/fluff"
    else
        ok "fluff was not installed in $BIN_DIR"
    fi
    remove_from_omarchy
    if [[ -d "$DATA_DIR" ]]; then
        rm -rf "$DATA_DIR"
        ok "removed $DATA_DIR (downloaded source and install record)"
    fi
}

main() {
    local mode=install
    for arg in "$@"; do
        case "$arg" in
            --uninstall) mode=uninstall ;;
            --force) FORCE=1 ;;
            -h | --help)
                sed -n '2,17p' "${BASH_SOURCE[0]:-/dev/null}" 2> /dev/null | sed 's/^# \{0,1\}//'
                exit 0
                ;;
            *) die "unknown option: $arg (try --help)" ;;
        esac
    done
    if [[ "$mode" == uninstall ]]; then
        uninstall_fluff
    else
        install_fluff
    fi
}

if [[ -n ${BASH_SOURCE[0]:-} && ${BASH_SOURCE[0]} != "$0" ]]; then
    :
else
    main "$@"
fi
