#!/usr/bin/env bash

# Report toolchain versions.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Report a tool version.
function show_version() {
    "${@}" --version
}

# Report a tool version if installed on the host.
function show_version_if_present() {
    if ! command -v "${1}" >/dev/null; then
        log_info "${1} is not installed"
        return
    fi
    show_version "${@}"
}

# Report where a tool is installed (fallback if tool has no version).
function show_path() {
    command -v "${1}"
}

# Check that a tool reports the expected version.
function require_version() {
    local tool="${1}"
    local expected="${2}"
    local reported

    reported="$(show_version "${tool}")"
    echo "${reported}"

    if [[ "${reported}" != "${expected}" ]]; then
        log_error "${tool} reports ${reported}, expected ${expected}"
        return 1
    fi
}

# Check that a tool is the GNU implementation.
function require_gnu() {
    local tool="${1}"
    local package="${2}"
    local reported

    reported="$(show_version "${tool}" 2>&1 || true)"
    echo "${reported}"

    if [[ "${reported}" != *"GNU"* ]]; then
        log_error "${tool} is not the GNU implementation; on macOS, brew install ${package}"
        return 1
    fi
}

show_version bash
require_gnu "${VARCH_TAR}" gnu-tar
require_gnu "${VARCH_SHA256SUM}" coreutils
require_gnu "${VARCH_MKTEMP}" coreutils
show_version wget
show_version make
show_version rustc
show_version rustfmt
show_version cargo
show_version verus
show_version z3
show_version verusfmt
show_path verusdoc
show_version cargo deny
show_version llvm-config
show_version clang++
show_version clang-format
show_version llvm-mc
show_version ld.lld
show_version llvm-strip
show_version_if_present qemu-aarch64
show_version shellcheck
show_version shfmt
show_version pestfmt
show_version rumdl
show_version rulesync
show_version actionlint
show_version fastfetch
show_version python3
require_version opam "${VARCH_OPAM_VERSION}"
