function begin_group() {
    local title="${1}"

    echo "::group::${title}"
}

function end_group() {
    echo "::endgroup::"
}

function log_error() {
    echo "::error::${1}"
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
