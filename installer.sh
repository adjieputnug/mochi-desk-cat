#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
CONFIG_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}"
BIN_DIR="${HOME}/.local/bin"
DESKTOP_DIR="${DATA_DIR}/applications"
DESKTOP_FILE="${DESKTOP_DIR}/mochi-desk-cat.desktop"
SCREENSAVER_DIR="${DESKTOP_DIR}/screensavers"
SCREENSAVER_FILE="${SCREENSAVER_DIR}/mochi-desk-cat-screensaver.desktop"
ICON_DIR="${DATA_DIR}/icons/hicolor/64x64/apps"
ICON_FILE="${ICON_DIR}/mochi-desk-cat.png"
AUTOSTART_DIR="${CONFIG_DIR}/autostart"
AUTOSTART_FILE="${AUTOSTART_DIR}/mochi-desk-cat.desktop"
KDE_WALLPAPER_DIR="${DATA_DIR}/plasma/wallpapers/com.adjieputnug.mochideskcat"
GNOME_EXT_DIR="${DATA_DIR}/gnome-shell/extensions/mochi-desk-cat@adjieputnug"
WALLPAPER_DIR="${DATA_DIR}/mochi-desk-cat"
WALLPAPER_FILE="${WALLPAPER_DIR}/lockscreen-wallpaper.png"
BIN="${SCRIPT_DIR}/target/release/mochi-desk-cat"
MIN_RUST_MAJOR=1
MIN_RUST_MINOR=85

ENABLE_AUTOSTART=1
INSTALL_LOCKSCREEN=0
LOCKSCREEN_DE="auto"
MODE="install"

usage() {
    cat <<EOF
Usage: ./installer.sh [OPTIONS]

Universal Linux installer for Mochi Desk Cat.

Options:
  --no-autostart             Do not create an XDG autostart entry on login
  --install-lockscreen       Install lockscreen/screensaver integration for your DE
  --lockscreen-de <TARGET>   Target DE: auto (default), kde, gnome, x11, wlroots, or all
  --uninstall                Remove desktop launcher, icon, autostart, and lockscreen files
  -h, --help                 Show this help message and exit
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --no-autostart)
            ENABLE_AUTOSTART=0
            shift
            ;;
        --install-lockscreen)
            INSTALL_LOCKSCREEN=1
            shift
            ;;
        --lockscreen-de)
            if [[ $# -lt 2 ]]; then
                echo "Error: --lockscreen-de requires a value (auto|kde|gnome|x11|wlroots|all)." >&2
                exit 1
            fi
            LOCKSCREEN_DE="$2"
            INSTALL_LOCKSCREEN=1
            shift 2
            ;;
        --uninstall)
            MODE="uninstall"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Error: Unknown option '$1'." >&2
            usage >&2
            exit 1
            ;;
    esac
done

refresh_desktop_caches() {
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "${DATA_DIR}/icons/hicolor" >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "${DESKTOP_DIR}" >/dev/null 2>&1 || true
    fi
    if command -v kbuildsycoca6 >/dev/null 2>&1; then
        kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
    elif command -v kbuildsycoca5 >/dev/null 2>&1; then
        kbuildsycoca5 --noincremental >/dev/null 2>&1 || true
    fi
}

if [[ "${MODE}" == "uninstall" ]]; then
    echo "==> Uninstalling Mochi Desk Cat desktop and lockscreen entries..."
    rm -f "${DESKTOP_FILE}" "${AUTOSTART_FILE}" "${ICON_FILE}" "${SCREENSAVER_FILE}" "${BIN_DIR}/mochi-desk-cat"
    rm -rf "${KDE_WALLPAPER_DIR}" "${GNOME_EXT_DIR}" "${WALLPAPER_DIR}"
    refresh_desktop_caches
    echo "==> Done! Desktop launcher, autostart entry, icon, and lockscreen integrations removed."
    exit 0
fi

echo "==> Installing Mochi Desk Cat (Pure Rust)..."

# ---------------------------------------------------------------------------
# 1. Helper functions for Rust version check & cross-distro dependencies
# ---------------------------------------------------------------------------
load_cargo_env() {
    if [[ -f "${HOME}/.cargo/env" ]]; then
        # shellcheck source=/dev/null
        . "${HOME}/.cargo/env"
    fi
}

rust_version_ok() {
    command -v cargo >/dev/null 2>&1 || return 1
    command -v rustc >/dev/null 2>&1 || return 1
    local ver major minor
    ver="$(rustc --version 2>/dev/null | awk '{print $2}')"
    [[ "${ver}" =~ ^([0-9]+)\.([0-9]+) ]] || return 1
    major="${BASH_REMATCH[1]}"
    minor="${BASH_REMATCH[2]}"
    if (( major > MIN_RUST_MAJOR )) || (( major == MIN_RUST_MAJOR && minor >= MIN_RUST_MINOR )); then
        return 0
    fi
    return 1
}

get_sudo() {
    if [[ "${EUID}" -eq 0 ]]; then
        echo ""
    elif command -v sudo >/dev/null 2>&1; then
        echo "sudo"
    elif command -v doas >/dev/null 2>&1; then
        echo "doas"
    else
        echo ""
    fi
}

has_linker() {
    command -v cc >/dev/null 2>&1 || command -v gcc >/dev/null 2>&1 || command -v clang >/dev/null 2>&1
}

install_system_deps() {
    local need_linker=0
    local need_curl=0
    local need_wmctrl=0
    has_linker || need_linker=1
    command -v curl >/dev/null 2>&1 || need_curl=1
    command -v wmctrl >/dev/null 2>&1 || need_wmctrl=1

    if [[ "${need_linker}" -eq 0 && "${need_curl}" -eq 0 && "${need_wmctrl}" -eq 0 ]]; then
        return 0
    fi

    if [[ -f /etc/NIXOS ]] || (command -v nix-shell >/dev/null 2>&1 && ! command -v apt-get >/dev/null 2>&1 && ! command -v dnf >/dev/null 2>&1 && ! command -v pacman >/dev/null 2>&1); then
        if [[ "${need_linker}" -eq 1 ]] || ! rust_version_ok; then
            echo "==> Detected NixOS / Nix environment."
            echo "    Please enter a shell with the required tools, then re-run ./installer.sh:"
            echo "      nix-shell -p cargo rustc gcc wmctrl"
        fi
        return 0
    fi

    if command -v rpm-ostree >/dev/null 2>&1 && [[ -e /run/ostree-booted ]]; then
        echo "==> Detected rpm-ostree (immutable Linux)."
        if [[ "${need_linker}" -eq 1 ]]; then
            echo "Note: A C compiler (gcc/cc) is missing. Layer it with 'sudo rpm-ostree install gcc wmctrl' or use a distrobox/toolbox."
        fi
        if [[ "${need_wmctrl}" -eq 1 ]]; then
            echo "Note: Optional 'wmctrl' is missing (window-ledge jumping works best with it)."
        fi
        return 0
    fi

    local sudo_cmd
    sudo_cmd="$(get_sudo)"
    if [[ "${EUID}" -ne 0 && -z "${sudo_cmd}" ]]; then
        echo "Note: Neither 'sudo' nor 'doas' found; skipping system package install."
        return 0
    fi

    if command -v apt-get >/dev/null 2>&1; then
        echo "==> Detected Debian/Ubuntu-based distro (apt-get)."
        ${sudo_cmd} apt-get update -y && \
            ${sudo_cmd} apt-get install -y build-essential curl wmctrl || true
    elif command -v dnf5 >/dev/null 2>&1; then
        echo "==> Detected Fedora/RHEL-based distro (dnf5)."
        ${sudo_cmd} dnf5 install -y gcc curl wmctrl || true
    elif command -v dnf >/dev/null 2>&1; then
        echo "==> Detected Fedora/RHEL-based distro (dnf)."
        ${sudo_cmd} dnf install -y gcc curl wmctrl || true
    elif command -v pacman >/dev/null 2>&1; then
        echo "==> Detected Arch-based distro (pacman)."
        ${sudo_cmd} pacman -S --needed --noconfirm base-devel curl wmctrl || true
    elif command -v zypper >/dev/null 2>&1; then
        echo "==> Detected openSUSE (zypper)."
        ${sudo_cmd} zypper --non-interactive install gcc curl wmctrl || true
    elif command -v xbps-install >/dev/null 2>&1; then
        echo "==> Detected Void Linux (xbps-install)."
        ${sudo_cmd} xbps-install -Sy base-devel curl wmctrl || true
    elif command -v apk >/dev/null 2>&1; then
        echo "==> Detected Alpine Linux (apk)."
        ${sudo_cmd} apk add build-base curl wmctrl || true
    elif command -v eopkg >/dev/null 2>&1; then
        echo "==> Detected Solus (eopkg)."
        ${sudo_cmd} eopkg install -y -c system.devel curl wmctrl || true
    elif command -v emerge >/dev/null 2>&1; then
        echo "==> Detected Gentoo (emerge)."
        ${sudo_cmd} emerge --noreplace sys-devel/gcc net-misc/curl x11-misc/wmctrl || true
    else
        echo "Note: No supported package manager detected; ensuring Rust via rustup if needed."
    fi
}

install_rustup_if_needed() {
    load_cargo_env
    if rust_version_ok; then
        echo "==> Found compatible Rust toolchain: $(rustc --version)"
        return 0
    fi

    if command -v rustup >/dev/null 2>&1; then
        echo "==> Updating Rust toolchain via rustup (requires >= ${MIN_RUST_MAJOR}.${MIN_RUST_MINOR} for edition 2024)..."
        rustup toolchain install stable
        rustup default stable
        load_cargo_env
        return 0
    fi

    if ! command -v curl >/dev/null 2>&1; then
        echo "Error: 'curl' is required to install Rust via rustup." >&2
        exit 1
    fi

    echo "==> Installing Rust stable toolchain via rustup (requires >= ${MIN_RUST_MAJOR}.${MIN_RUST_MINOR})..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
    load_cargo_env
}

detect_lockscreen_targets() {
    if [[ "${LOCKSCREEN_DE}" == "all" ]]; then
        echo "kde gnome x11 wlroots"
        return 0
    elif [[ "${LOCKSCREEN_DE}" != "auto" ]]; then
        echo "${LOCKSCREEN_DE}"
        return 0
    fi

    local de="${XDG_CURRENT_DESKTOP:-} ${DESKTOP_SESSION:-}"
    local de_lc
    de_lc="$(echo "${de}" | tr '[:upper:]' '[:lower:]')"
    local targets=""
    if [[ "${de_lc}" == *"kde"* || "${de_lc}" == *"plasma"* ]]; then
        targets="kde"
    elif [[ "${de_lc}" == *"gnome"* ]]; then
        targets="gnome"
    elif [[ "${de_lc}" == *"xfce"* || "${de_lc}" == *"mate"* || "${de_lc}" == *"cinnamon"* ]]; then
        targets="x11"
    elif [[ "${de_lc}" == *"hyprland"* || "${de_lc}" == *"sway"* ]]; then
        targets="wlroots"
    else
        targets="x11 wlroots"
    fi
    echo "${targets}"
}

install_lockscreen_integration() {
    local target="$1"
    case "${target}" in
        kde)
            echo "==> Installing KDE Plasma 6 lockscreen wallpaper plugin..."
            rm -rf "${KDE_WALLPAPER_DIR}"
            mkdir -p "$(dirname "${KDE_WALLPAPER_DIR}")"
            cp -r "${SCRIPT_DIR}/lockscreen/kde-plasma6/com.adjieputnug.mochideskcat" "${KDE_WALLPAPER_DIR}"
            "${BIN}" --export-lockscreen-assets "${KDE_WALLPAPER_DIR}/contents/images"
            echo "    Installed: ${KDE_WALLPAPER_DIR}"
            echo "    Enable in: System Settings -> Screen Locking -> Configure Appearance -> Mochi Desk Cat"
            ;;
        gnome)
            echo "==> Installing GNOME Shell lockscreen extension (unlock-dialog)..."
            rm -rf "${GNOME_EXT_DIR}"
            mkdir -p "$(dirname "${GNOME_EXT_DIR}")"
            cp -r "${SCRIPT_DIR}/lockscreen/gnome-shell/mochi-desk-cat@adjieputnug" "${GNOME_EXT_DIR}"
            "${BIN}" --export-lockscreen-assets "${GNOME_EXT_DIR}/assets"
            if command -v glib-compile-schemas >/dev/null 2>&1; then
                glib-compile-schemas "${GNOME_EXT_DIR}/schemas" || true
            else
                echo "Note: 'glib-compile-schemas' not found; install glib2 dev tools and re-run schema compilation."
            fi
            if command -v gnome-extensions >/dev/null 2>&1; then
                gnome-extensions enable mochi-desk-cat@adjieputnug >/dev/null 2>&1 || true
            fi
            echo "    Installed: ${GNOME_EXT_DIR}"
            echo "    Configure cat count & models in GNOME Extensions -> Mochi Desk Cat Lockscreen."
            ;;
        x11)
            echo "==> Installing X11 lockscreen/screensaver module (XFCE / MATE / Cinnamon)..."
            mkdir -p "${SCREENSAVER_DIR}"
            sed "s|@EXEC_PATH@|${SCRIPT_DIR}/run.sh|g" \
                "${SCRIPT_DIR}/lockscreen/x11-screensaver/mochi-desk-cat-screensaver.desktop.in" \
                > "${SCREENSAVER_FILE}"
            chmod 644 "${SCREENSAVER_FILE}"
            echo "    Installed: ${SCREENSAVER_FILE}"
            echo "    Select 'Mochi Desk Cat' inside xfce4-screensaver, mate-screensaver, or xscreensaver."
            ;;
        wlroots)
            echo "==> Setting up Hyprland / Sway lockscreen wallpaper & pre-lock snippets..."
            mkdir -p "${WALLPAPER_DIR}"
            "${BIN}" --export-lockscreen-wallpaper "${WALLPAPER_FILE}" --count 3 --bg-color "#1b2230"
            echo "    Wallpaper generated: ${WALLPAPER_FILE}"
            echo "    Snippets available in: ${SCRIPT_DIR}/lockscreen/wlroots/"
            echo "      - hyprlock-snippet.conf"
            echo "      - hypridle-snippet.conf"
            echo "      - swayidle-snippet.sh"
            ;;
        *)
            echo "Warning: Unknown lockscreen target '${target}'. Valid values: kde, gnome, x11, wlroots, all." >&2
            ;;
    esac
}

# ---------------------------------------------------------------------------
# 2. Check / install dependencies & Rust toolchain
# ---------------------------------------------------------------------------
load_cargo_env
install_system_deps
install_rustup_if_needed

if ! rust_version_ok; then
    echo "Error: Rust >= ${MIN_RUST_MAJOR}.${MIN_RUST_MINOR} is required for Cargo edition 2024." >&2
    echo "Install or update via https://rustup.rs and re-run ./installer.sh." >&2
    exit 1
fi

if ! has_linker; then
    echo "Error: A C compiler/linker (gcc, cc, or clang) is required to compile Rust crates." >&2
    echo "Please install your distro's build tools and re-run ./installer.sh." >&2
    exit 1
fi

# ---------------------------------------------------------------------------
# 3. Build optimized release binary & CLI symlink
# ---------------------------------------------------------------------------
echo "==> Building release binary..."
(cd "${SCRIPT_DIR}" && cargo build --release)
chmod +x "${SCRIPT_DIR}/run.sh"
mkdir -p "${BIN_DIR}"
ln -sf "${SCRIPT_DIR}/run.sh" "${BIN_DIR}/mochi-desk-cat"

# ---------------------------------------------------------------------------
# 4. Export Start Menu icon & register XDG desktop/autostart entries
# ---------------------------------------------------------------------------
mkdir -p "${ICON_DIR}"
"${BIN}" --export-icon "${ICON_FILE}"
echo "==> Installed icon: ${ICON_FILE}"

mkdir -p "${DESKTOP_DIR}"
cat > "${DESKTOP_FILE}" <<EOF
[Desktop Entry]
Type=Application
Name=Mochi Desk Cat
Comment=Ultra-lightweight chubby doodle Desktop Pet and Keyboard Cat
Exec="${SCRIPT_DIR}/run.sh"
Icon=${ICON_FILE}
Terminal=false
Categories=Utility;Amusement;
StartupNotify=false
EOF
chmod 644 "${DESKTOP_FILE}"
echo "==> Installed desktop launcher: ${DESKTOP_FILE}"

if [[ "${ENABLE_AUTOSTART}" -eq 1 ]]; then
    mkdir -p "${AUTOSTART_DIR}"
    cat > "${AUTOSTART_FILE}" <<EOF
[Desktop Entry]
Type=Application
Name=Mochi Desk Cat
Comment=Ultra-lightweight chubby doodle Desktop Pet and Keyboard Cat
Exec="${SCRIPT_DIR}/run.sh"
Icon=${ICON_FILE}
Terminal=false
Categories=Utility;Amusement;
StartupNotify=false
X-GNOME-Autostart-enabled=true
EOF
    chmod 644 "${AUTOSTART_FILE}"
    echo "==> Enabled autostart on login: ${AUTOSTART_FILE}"
else
    rm -f "${AUTOSTART_FILE}"
    echo "==> Skipped autostart entry (--no-autostart)."
fi

# ---------------------------------------------------------------------------
# 5. Optional Multi-DE Lockscreen / Screensaver integration
# ---------------------------------------------------------------------------
if [[ "${INSTALL_LOCKSCREEN}" -eq 1 ]]; then
    for target in $(detect_lockscreen_targets); do
        install_lockscreen_integration "${target}"
    done
fi

refresh_desktop_caches

# ---------------------------------------------------------------------------
# 6. Helpful Wayland tip
# ---------------------------------------------------------------------------
CURRENT_USER="${USER:-$(id -un)}"
if ! id -nG "${CURRENT_USER}" 2>/dev/null | tr ' ' '\n' | grep -qx "input"; then
    echo ""
    echo "Tip: To enable global keyboard & cursor detection on Wayland while using other apps, run:"
    echo "  sudo usermod -aG input \$USER"
    echo "Then log out and log back in."
fi

echo ""
echo "==> Done! Launch 'Mochi Desk Cat' from your Start Menu or run: ${SCRIPT_DIR}/run.sh"
