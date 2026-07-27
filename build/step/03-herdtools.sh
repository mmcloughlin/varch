#!/usr/bin/env bash

# Build aslref, the pinned reference implementation of ASL.

set -euo pipefail

source build/lib/config.sh
source build/lib/lib.sh

# Stamp file recording what produced the install.
#
# The directory is keyed on the herdtools7 pin alone, so without the compiler
# version here a switch bump would leave a prefix built by the old one.
stamp="${BIASM_HERDTOOLS7_DIR}/.installed"
stamp_content="ocaml=${BIASM_OCAML_VERSION} herdtools7=${BIASM_HERDTOOLS7_SHA}"

# Early exit if the pinned tools are already installed.
if [[ -f "${stamp}" && "$(cat "${stamp}")" == "${stamp_content}" ]]; then
    "${BIASM_ASLREF_PATH}" --version
    exit 0
fi

# Fetch and extract pinned herdtools7 source.
archive="$(fetch_archive \
    "https://github.com/herd/herdtools7/archive/${BIASM_HERDTOOLS7_SHA}.tar.gz" \
    "${BIASM_HERDTOOLS7_SHA256}" \
    "${BIASM_CACHE_DIR}")"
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

# Install aslref into a clean prefix.
rm -rf "${BIASM_HERDTOOLS7_PREFIX}"
opam exec --switch "${BIASM_OCAML_VERSION}" -- \
    make -C "${BIASM_HERDTOOLS7_SRC}" PREFIX="${BIASM_HERDTOOLS7_PREFIX}" \
    build-aslref install-aslref

# Verify installation and record what produced it.
"${BIASM_ASLREF_PATH}" --version
echo "${stamp_content}" >"${stamp}"
