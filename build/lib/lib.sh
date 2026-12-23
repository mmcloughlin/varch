# Build helpers.

# ANSI escape codes.
BOLD=$'\033[1m'
RED=$'\033[31m'
GREEN=$'\033[32m'
YELLOW=$'\033[33m'
CYAN=$'\033[36m'
RESET=$'\033[0m'

function in_ci() {
    [[ -n "${CI:-}" ]]
}

# Reports whether strict mode is enabled.
function in_strict_mode() {
    [[ -n "${VARCH_STRICT:-}" ]]
}

function in_github_actions() {
    [[ "${GITHUB_ACTIONS:-}" == "true" ]]
}

function begin_group() {
    local title="${1}"

    if in_github_actions; then
        echo "::group::${title}"
    else
        echo "${BOLD}--- ${title}${RESET}"
    fi
}

function end_group() {
    if in_github_actions; then
        echo "::endgroup::"
    fi
}

function log_error() {
    if in_github_actions; then
        echo "::error::${1}" >&2
    else
        echo "${BOLD}${RED}error:${RESET} ${1}" >&2
    fi
}

function log_warning() {
    if in_github_actions; then
        echo "::warning::${1}" >&2
    else
        echo "${BOLD}${YELLOW}warning:${RESET} ${1}" >&2
    fi
}

function log_notice() {
    if in_github_actions; then
        echo "::notice::${1}" >&2
    else
        echo "${BOLD}${CYAN}notice:${RESET} ${1}" >&2
    fi
}

function log_info() {
    echo "${BOLD}${GREEN}info:${RESET} ${1}" >&2
}

# Log an error and exit.
function log_fatal() {
    log_error "${1}"
    exit 1
}

# Report an error in strict mode and a warning otherwise.
function fail_if_strict() {
    local message="${1}"

    if in_strict_mode; then
        log_fatal "${message}"
    fi
    log_warning "${message}"
    log_notice "this is an error in strict mode"
}

# Verify that a file matches an expected SHA256 hash.
function check_sha256() {
    local path="${1}"
    local sha256="${2}"

    echo "${sha256}  ${path}" | "${VARCH_SHA256SUM}" --check --quiet >&2
}

# Place a verified file in the hash-addressed download cache and print its path.
function fetch_file() {
    local url="${1}"
    local sha256="${2}"
    local cache_dir="${3}"

    local path="${cache_dir}/${sha256}"

    mkdir -p "${cache_dir}"

    if [[ -f "${path}" ]]; then
        log_info "using cached download: ${path}"
        check_sha256 "${path}" "${sha256}"
    else
        # Download under a temporary name, so an interrupted transfer
        # never lands under the hash it failed to produce.
        log_info "downloading: ${url}"
        wget --quiet --output-document "${path}.download" "${url}"
        check_sha256 "${path}.download" "${sha256}"
        mv "${path}.download" "${path}"
    fi

    echo "${path}"
}

# Place a verified file at a stable path.
function stage_file() {
    local url="${1}"
    local sha256="${2}"
    local cache_dir="${3}"
    local path="${4}"

    local cached
    cached="$(fetch_file "${url}" "${sha256}" "${cache_dir}")"
    cp "${cached}" "${path}"
}

# Replace a directory with the contents of an archive.
function extract_archive() {
    local archive="${1}"
    local dest="${2}"
    local strip="${3:-0}"

    # Start from an empty destination directory.
    rm -rf "${dest}"
    mkdir -p "${dest}"

    # Extract the archive into the destination directory.
    #
    # The pax option drops the extended attributes and file flags some
    # archives carry. They are not part of the contents, and tar warns each
    # time it meets a keyword it does not recognise.
    "${VARCH_TAR}" -xzf "${archive}" -C "${dest}" --strip-components "${strip}" \
        --pax-option="delete=LIBARCHIVE.xattr.*,delete=SCHILY.fflags"
}

# Digest over the given files, insensitive to the order of their lines.
#
# Some generators are non-deterministic, reordering lines between runs that
# produced the same content. A digest over the bytes as written would move
# with them.
function canonical_sha256() {
    LC_ALL=C sort "${@}" | "${VARCH_SHA256SUM}" | cut -d ' ' -f 1
}

# Digest over the given files' paths and contents, in the order given.
function files_sha256() {
    "${VARCH_SHA256SUM}" "${@}" | "${VARCH_SHA256SUM}" | cut -d ' ' -f 1
}
