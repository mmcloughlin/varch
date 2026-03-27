# ANSI escape codes.
BOLD=$'\033[1m'
RED=$'\033[31m'
YELLOW=$'\033[33m'
CYAN=$'\033[36m'
RESET=$'\033[0m'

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
        echo "::error::${1}"
    else
        echo "${BOLD}${RED}error:${RESET} ${1}" >&2
    fi
}

function log_warning() {
    if in_github_actions; then
        echo "::warning::${1}"
    else
        echo "${BOLD}${YELLOW}warning:${RESET} ${1}" >&2
    fi
}

function log_notice() {
    if in_github_actions; then
        echo "::notice::${1}"
    else
        echo "${BOLD}${CYAN}notice:${RESET} ${1}" >&2
    fi
}

function make_clean_directory() {
    local path="${1}"

    rm -rf "${path}"
    mkdir -p "${path}"
}

function enter_working_directory() {
    local name="${1}"

    working_dir="${VASM_TMP_DIR}/${name}"
    make_clean_directory "${working_dir}"
    pushd "${working_dir}"
}
