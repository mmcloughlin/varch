#!/usr/bin/env bash

# Build aslref, the pinned reference implementation of ASL.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Early exit if already installed. Use a stamp file to track completion.
stamp="${BIASM_HERDTOOLS7_DIR}/.installed"
if [[ -f "${stamp}" ]]; then
    "${BIASM_ASLREF_PATH}" --version
    exit 0
fi

# Fetch and extract pinned herdtools7 source.
archive="$(fetch_file \
    "https://github.com/herd/herdtools7/archive/${BIASM_HERDTOOLS7_SHA}.tar.gz" \
    "${BIASM_HERDTOOLS7_SHA256}" \
    "${BIASM_CACHE_DIR}" \
    ".tar.gz")"
extract_archive "${archive}" "${BIASM_HERDTOOLS7_SRC}" 1

# Setup dedicated opam root.
if [[ ! -d "${OPAMROOT}" ]]; then
    opam init --bare --no-setup --disable-sandboxing --yes
fi

if ! opam switch list --short | grep -qx "${BIASM_OCAML_VERSION}"; then
    opam switch create "${BIASM_OCAML_VERSION}" --yes
fi

# Install opam dependencies.
opam_file="${BIASM_HERDTOOLS7_SRC}/herdtools7.opam"
[[ -f "${opam_file}" ]]
opam install "${opam_file}" \
    --switch "${BIASM_OCAML_VERSION}" --deps-only --yes

# Log installed opam packages.
opam list --switch "${BIASM_OCAML_VERSION}" --installed --short --columns=package,version

# Upstream's own targets for aslref alone; installing the whole suite
# would build thirty binaries we never run.
opam exec --switch "${BIASM_OCAML_VERSION}" -- \
    make -C "${BIASM_HERDTOOLS7_SRC}" PREFIX="${BIASM_HERDTOOLS7_PREFIX}" \
    build-aslref install-aslref

# Verify installation and mark completion.
"${BIASM_ASLREF_PATH}" --version
touch "${stamp}"
