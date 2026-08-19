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

# Verify that a file matches an expected SHA256 hash.
function check_sha256() {
    local path="${1}"
    local sha256="${2}"

    echo "${sha256}  ${path}" | sha256sum --check --quiet >&2
}

# Place a verified archive in the hash-addressed download cache and
# print its path.
function fetch_archive() {
    local url="${1}"
    local sha256="${2}"
    local cache_dir="${3}"

    local archive="${cache_dir}/${sha256}.tar.gz"

    mkdir -p "${cache_dir}"

    if [[ -f "${archive}" ]]; then
        log_info "using cached archive: ${archive}"
        check_sha256 "${archive}" "${sha256}"
    else
        # Download under a temporary name, so an interrupted transfer
        # never lands under the hash it failed to produce.
        log_info "downloading: ${url}"
        wget --quiet --output-document "${archive}.download" "${url}"
        check_sha256 "${archive}.download" "${sha256}"
        mv "${archive}.download" "${archive}"
    fi

    echo "${archive}"
}

# Replace a directory with the contents of an archive.
function extract_archive() {
    local archive="${1}"
    local dest="${2}"
    local strip="${3:-0}"

    rm -rf "${dest}"
    mkdir -p "${dest}"
    tar -xzf "${archive}" -C "${dest}" --strip-components "${strip}"
}

# Digest over the given files, insensitive to the order of their lines.
#
# Some generators are non-deterministic, reordering lines between runs that
# produced the same content. A digest over the bytes as written would move
# with them.
function canonical_sha256() {
    LC_ALL=C sort "${@}" | sha256sum | cut -d ' ' -f 1
}
