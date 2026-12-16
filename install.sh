#!/usr/bin/env bash
set -euo pipefail
IFS=$'\n\t'

REPO="Praveensenpai/otopod"
RELEASE_URL="https://github.com/${REPO}/releases/latest/download/otopod-linux-x86_64.tar.gz"
BIN_DIR="${HOME}/.local/bin"
TMP_DIR=""

cleanup() {
    local exit_code=$?
    if [ -n "${TMP_DIR}" ] && [ -d "${TMP_DIR}" ]; then
        rm -rf "${TMP_DIR}"
    fi
    exit "${exit_code}"
}
trap cleanup EXIT INT TERM HUP

init_colors() {
    if [ -t 1 ]; then
        CYAN='\033[0;36m'
        GREEN='\033[0;32m'
        PURPLE='\033[0;35m'
        BLUE='\033[0;34m'
        YELLOW='\033[1;33m'
        RED='\033[0;31m'
        BOLD='\033[1m'
        NC='\033[0m'
    else
        CYAN=''
        GREEN=''
        PURPLE=''
        BLUE=''
        YELLOW=''
        RED=''
        BOLD=''
        NC=''
    fi
}

check_ffmpeg() {
    printf "%b\n" "${BLUE}Checking dependencies...${NC}"
    if command -v ffmpeg >/dev/null 2>&1; then
        printf "%b\n\n" "  ${GREEN}✔ ffmpeg is installed${NC}"
    else
        printf "%b\n" "  ${YELLOW}⚠ ffmpeg is not installed (required for single-pass audio extraction and condensing).${NC}"
        printf "%b\n\n" "    Install via your package manager (e.g. 'sudo pacman -S ffmpeg' or 'sudo apt install ffmpeg')."
    fi
}

resolve_local_dir() {
    local src="${BASH_SOURCE[0]:-}"
    if [ -n "${src}" ] && [ -f "${src}" ]; then
        cd "$(dirname "${src}")" 2>/dev/null && pwd
    fi
}

install_from_source() {
    local local_dir="$1"
    local version
    version="$(grep -m1 '^version' "${local_dir}/Cargo.toml" | cut -d '"' -f2 2>/dev/null || echo "latest")"
    printf "%b\n" "${BLUE}Local source detected. Building otopod v${version} with Cargo...${NC}" >&2
    cargo build --release --manifest-path "${local_dir}/Cargo.toml" >&2
    cp "${local_dir}/target/release/otopod" "${BIN_DIR}/otopod"
    printf "v%s" "${version}"
}

install_from_release() {
    local arch
    arch="$(uname -m)"
    if [ "${arch}" != "x86_64" ] && [ "${arch}" != "amd64" ]; then
        printf "%b\n" "${RED}Error: Pre-compiled binaries require x86_64 (found ${arch}).${NC}" >&2
        exit 1
    fi

    local latest_tag
    latest_tag="$(curl -4 -sSL "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null | grep -o '"tag_name": "[^"]*"' | cut -d'"' -f4 || true)"
    [ -z "${latest_tag}" ] && latest_tag="latest"

    printf "%b\n" "${BLUE}Downloading otopod ${latest_tag} pre-compiled binary from GitHub Releases...${NC}" >&2
    TMP_DIR="$(mktemp -d -t otopod_install.XXXXXXXXXX)"
    curl -4 -fL --connect-timeout 10 --retry 3 -sS "${RELEASE_URL}" -o "${TMP_DIR}/otopod.tar.gz"
    tar -xzf "${TMP_DIR}/otopod.tar.gz" -C "${TMP_DIR}"

    if [ -f "${TMP_DIR}/otopod" ]; then
        cp "${TMP_DIR}/otopod" "${BIN_DIR}/otopod"
    elif [ -f "${TMP_DIR}/dist/otopod" ]; then
        cp "${TMP_DIR}/dist/otopod" "${BIN_DIR}/otopod"
    else
        printf "%b\n" "${RED}Error: Archive did not contain otopod binary.${NC}" >&2
        exit 1
    fi

    printf "%s" "${latest_tag}"
}

sync_shell_aliases() {
    local alias_line="alias otopod='${BIN_DIR}/otopod'"
    local config
    for config in "${HOME}/.bashrc" "${HOME}/.zshrc"; do
        if [ -f "${config}" ] && ! grep -q "alias otopod=" "${config}" 2>/dev/null; then
            printf "\n%s\n" "${alias_line}" >> "${config}"
            printf "%b\n" "${BLUE}Added otopod alias to ${config}${NC}"
        fi
    done
}

main() {
    init_colors
    printf "%b\n\n" "${PURPLE}Installing otopod (Anime Audio Condenser)...${NC}"
    mkdir -p "${BIN_DIR}"
    check_ffmpeg

    local local_dir installed_ver
    local_dir="$(resolve_local_dir)"
    if [ -n "${local_dir}" ] && [ -f "${local_dir}/Cargo.toml" ] && command -v cargo >/dev/null 2>&1; then
        installed_ver="$(install_from_source "${local_dir}")"
    else
        installed_ver="$(install_from_release)"
    fi

    if [ ! -s "${BIN_DIR}/otopod" ]; then
        printf "%b\n" "${RED}Error: Failed to install otopod binary.${NC}" >&2
        exit 1
    fi

    chmod +x "${BIN_DIR}/otopod"
    if [ -d "${HOME}/.cargo/bin" ]; then
        cp "${BIN_DIR}/otopod" "${HOME}/.cargo/bin/otopod"
    fi
    printf "%b\n" "${GREEN}✔ Installed otopod ${installed_ver} to ${BIN_DIR}/otopod${NC}"

    sync_shell_aliases
    printf "\n%b\n" "${GREEN}${BOLD}otopod ${installed_ver} installation completed!${NC}"
    printf "%b\n" "Run it anytime with: ${CYAN}otopod${NC}"
}

main "$@"
