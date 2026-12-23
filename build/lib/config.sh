# Build configuration.

# Repository root.
#
# The physical path, so that reaching a checkout through a symlink cannot give
# it a second identity.
VARCH_REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"

# Strict mode, under which a check that would warn fails instead.
#
# CI runs in strict mode.
VARCH_STRICT="${VARCH_STRICT:-${CI:+1}}"

# GNU tools.
#
# Homebrew installs them under g-prefixed names on macOS.
VARCH_TAR="$(command -v gtar || echo tar)"
VARCH_SHA256SUM="$(command -v gsha256sum || echo sha256sum)"
VARCH_MKTEMP="$(command -v gmktemp || echo mktemp)"

# Helper programs for the build.
export PATH="${VARCH_REPO_ROOT}/build/tools:${PATH}"

# SDK for Clang on macOS.
#
# Unlike Apple's Clang, a stock LLVM release Clang does not find the SDK
# automatically. Set using `xcrun` if available.
if command -v xcrun >/dev/null; then
    SDKROOT="${SDKROOT:-$(xcrun --show-sdk-path)}"
    export SDKROOT
fi

# Identifier for this checkout.
#
# The path decides it, since two checkouts cannot occupy one path. The
# basename is carried so a build directory can be recognised on sight.
VARCH_CHECKOUT_NAME="$(basename "${VARCH_REPO_ROOT}")"
VARCH_CHECKOUT_HASH="$(printf '%s' "${VARCH_REPO_ROOT}" | "${VARCH_SHA256SUM}" | cut -d ' ' -f 1)"
VARCH_CHECKOUT_ID="${VARCH_CHECKOUT_NAME}-${VARCH_CHECKOUT_HASH:0:8}"

# Inputs shared by every checkout, defaulting to an XDG cache location.
#
# These are downloaded or built from pinned sources, so they hold the same
# bytes wherever they are built from.
VARCH_SHARED_DIR="${VARCH_SHARED_DIR:-${XDG_CACHE_HOME:-${HOME}/.cache}/biasm}"

VARCH_CACHE_DIR="${VARCH_SHARED_DIR}/cache"
VARCH_DATA_DIR="${VARCH_SHARED_DIR}/data"
VARCH_DOC_DIR="${VARCH_SHARED_DIR}/doc"
VARCH_TOOLS_DIR="${VARCH_SHARED_DIR}/tools"

# Output derived by this checkout, private to it.
#
# Bundling replaces the ASL directory wholesale, so checkouts sharing one
# overwrite each other's.
VARCH_BUILD_DIR="${VARCH_BUILD_DIR:-${VARCH_SHARED_DIR}/build/${VARCH_CHECKOUT_ID}}"

VARCH_ASL_DIR="${VARCH_BUILD_DIR}/asl"
VARCH_BPF_BUILD_DIR="${VARCH_BUILD_DIR}/bpf"
VARCH_SPEC_DIR="${VARCH_BUILD_DIR}/spec"
VARCH_TMP_DIR="${VARCH_BUILD_DIR}/tmp"
VARCH_REPORTS_DIR="${VARCH_BUILD_DIR}/reports"

# Install prefix for internal tools.
VARCH_PREFIX="${VARCH_BUILD_DIR}/prefix"

# External assembler LLVM driver.
VARCH_EXTASM_LLVM_PATH="${VARCH_PREFIX}/bin/extasm-llvm"

# Data configuration for AArch64 architecture.
VARCH_AARCH64_DATA_DIR="${VARCH_DATA_DIR}/aarch64"
VARCH_SPEC_RELEASE="2026-06"

VARCH_ISA_DATA_NAME="isa"
VARCH_ISA_SPEC_NAME="ISA_A64_xml_A_profile-${VARCH_SPEC_RELEASE}"
VARCH_ISA_SPEC_SHA256="63a01a1696483bbe2edfef9e0f0cd053d6c1c619ec0587876cb7a60bb344f354"
VARCH_ISA_DATA_PATH="${VARCH_AARCH64_DATA_DIR}/${VARCH_ISA_DATA_NAME}/${VARCH_ISA_SPEC_NAME}"

VARCH_AARCHMRS_DATA_NAME="aarchmrs"
VARCH_AARCHMRS_SPEC_NAME="AARCHMRS_OPENSOURCE_A_profile_FAT-${VARCH_SPEC_RELEASE}"
VARCH_AARCHMRS_SPEC_SHA256="fe458c521745cc2d07244c416106add69ae8faa12fa3da8aad34fa76ab29399a"
VARCH_AARCHMRS_DATA_PATH="${VARCH_AARCH64_DATA_DIR}/${VARCH_AARCHMRS_DATA_NAME}"

VARCH_FEATURES_DATA_NAME="features"
VARCH_FEATURES_SPEC_NAME="AARCHMRS_A_profile_FAT-${VARCH_SPEC_RELEASE}"
VARCH_FEATURES_SPEC_SHA256="c9a187b6a0da7674f1628bb10d0987ac3e83dffddab4f3aea92790b7b057fc67"
VARCH_FEATURES_DATA_PATH="${VARCH_AARCH64_DATA_DIR}/${VARCH_FEATURES_DATA_NAME}/${VARCH_FEATURES_SPEC_NAME}"

VARCH_SYSREG_DATA_NAME="sysreg"
VARCH_SYSREG_SPEC_NAME="SysReg_xml_A_profile_FAT-${VARCH_SPEC_RELEASE}"
VARCH_SYSREG_SPEC_SHA256="a2c13d741e608272db0cba36d651ac0401a3905ff70c2166f7b337c2274bf0e9"
VARCH_SYSREG_DATA_PATH="${VARCH_AARCH64_DATA_DIR}/${VARCH_SYSREG_DATA_NAME}/${VARCH_SYSREG_SPEC_NAME}"

# Data configuration for BPF architecture.
VARCH_BPF_DATA_DIR="${VARCH_DATA_DIR}/bpf"

# IANA BPF Instructions registry (id bpf-instructions, updated 2024-11-22).
#
# IANA has made superficial edits since without changing the registry's updated
# date. The digest pins the file as served on 2026-10-13.
VARCH_BPF_REGISTRY_URL="https://www.iana.org/assignments/bpf-instructions/bpf-instructions.xml"
VARCH_BPF_REGISTRY_SHA256="82e0104d3e38407de99d7762d273148b2777ad56c9b73748c61424a497f1ceac"
VARCH_BPF_REGISTRY_PATH="${VARCH_BPF_DATA_DIR}/bpf-instructions.xml"

# RFC 9669, the BPF instruction set specification, as published XML.
VARCH_BPF_RFC_XML_URL="https://www.rfc-editor.org/rfc/rfc9669.xml"
VARCH_BPF_RFC_XML_SHA256="cfb0f343f92064b80c256ee938ffe695f0d0182b42a874658a2e8d9b35674138"
VARCH_BPF_RFC_XML_PATH="${VARCH_BPF_DATA_DIR}/rfc9669.xml"

# The same document in the text form the RFC Editor renders for reference.
VARCH_BPF_RFC_TEXT_URL="https://www.rfc-editor.org/rfc/rfc9669.txt"
VARCH_BPF_RFC_TEXT_SHA256="54f2d19798d73937befd63ebf7fa65f1a2f1d4a5be29404fb641ca73bb8a1469"
VARCH_BPF_RFC_TEXT_PATH="${VARCH_BPF_DATA_DIR}/rfc9669.txt"

# Tools dependencies.
#
# The opam root and everything built with it share one directory, keyed by
# the opam and OCaml versions, since a change to either can make what is
# built there unusable.
VARCH_OPAM_VERSION="2.6.1"
VARCH_OCAML_VERSION="5.4.1"
VARCH_OCAML_TOOLS_DIR="${VARCH_TOOLS_DIR}/ocaml-${VARCH_OCAML_VERSION}-opam-${VARCH_OPAM_VERSION}"
VARCH_OPAM_ROOT="${VARCH_OCAML_TOOLS_DIR}/opam"

# herdtools7, providing the ASL reference implementation in asllib.
VARCH_HERDTOOLS7_SHA="4101bc614642b3456f1ca9e3f5fd1c39f538c561"
VARCH_HERDTOOLS7_SHA256="b515096296007559853ea087403f8f800f1756e9b523a22276bc8d737d883dae"
VARCH_HERDTOOLS7_DIR="${VARCH_OCAML_TOOLS_DIR}/herdtools7-${VARCH_HERDTOOLS7_SHA}"
VARCH_HERDTOOLS7_SRC="${VARCH_HERDTOOLS7_DIR}/src"
VARCH_HERDTOOLS7_PREFIX="${VARCH_HERDTOOLS7_DIR}/prefix"
VARCH_ASLREF_PATH="${VARCH_HERDTOOLS7_PREFIX}/bin/aslref"

# bpf_conformance, the BPF conformance suite (main after release v0.0.7).
VARCH_BPF_CONFORMANCE_SHA="5feac6e60e177e543524344c381f70ee1e4169d0"
VARCH_BPF_CONFORMANCE_SHA256="37eb32d159789e7c55f44caf98e21714028c13c649f51804ea6e696a8edf507a"
VARCH_BPF_CONFORMANCE_DIR="${VARCH_TOOLS_DIR}/bpf-conformance-${VARCH_BPF_CONFORMANCE_SHA}"
VARCH_BPF_CONFORMANCE_SRC="${VARCH_BPF_CONFORMANCE_DIR}/src"

# The tests exported from the BPF conformance suite.
VARCH_BPF_CONFORMANCE_PATH="${VARCH_BPF_BUILD_DIR}/conformance.jsonl"

# Arm's ASL documents, from the Arm documentation service.
#
# A resource id names one file of one document version, and comes from the
# documentation service API at
# https://documentation-service.arm.com/documentation/<docid>/<version>.

# Architecture Specification Language Reference (docid ddi0626, version 00eac3).
VARCH_ASL_REFERENCE_RESOURCE_ID="6afc3d99c989957452741fbb"
VARCH_ASL_REFERENCE_SHA256="83ab12dc2e6c43b53c47af1105f456b07a3450ff633755263cb0afe828624a43"
VARCH_ASL_REFERENCE_PATH="${VARCH_DOC_DIR}/asl-reference.pdf"

# Architecture Specification Language Readers' Guide (docid 111069, version ca).
VARCH_ASL_READERS_GUIDE_RESOURCE_ID="6afc3d33c989957452741fb1"
VARCH_ASL_READERS_GUIDE_SHA256="6c7bcb5575e3da0bf762212149458c89e77ac4d0fd679ea908cc4c1f4bfc6e12"
VARCH_ASL_READERS_GUIDE_PATH="${VARCH_DOC_DIR}/asl-readers-guide.pdf"

# The typed tree exported from the ASL bundle.
VARCH_ASL_EXPORT_PATH="${VARCH_ASL_DIR}/export.jsonl"

# The target machine profile.
VARCH_ASL_PROFILE_DIR="${VARCH_REPO_ROOT}/asl/profile"

# Target architecture specifications.
VARCH_AARCH64_SPEC_DIR="${VARCH_SPEC_DIR}/aarch64"
VARCH_BPF_SPEC_DIR="${VARCH_SPEC_DIR}/bpf"

# Exported configuration.
export VARCH_STRICT
export VARCH_ASLREF_PATH
export VARCH_EXTASM_LLVM_PATH
export VARCH_ISA_DATA_PATH
export VARCH_AARCHMRS_DATA_PATH
export VARCH_FEATURES_DATA_PATH
export VARCH_SYSREG_DATA_PATH
export VARCH_BPF_DATA_DIR
export VARCH_BPF_REGISTRY_PATH
export VARCH_BPF_RFC_XML_PATH
export VARCH_BPF_RFC_TEXT_PATH
export VARCH_BPF_CONFORMANCE_PATH
export VARCH_ASL_DIR
export VARCH_ASL_EXPORT_PATH
export VARCH_ASL_PROFILE_DIR
export VARCH_ASL_REFERENCE_PATH
export VARCH_ASL_READERS_GUIDE_PATH
export VARCH_AARCH64_SPEC_DIR
export VARCH_BPF_SPEC_DIR
export VARCH_REPORTS_DIR

# Dedicated opam root for this project.
export OPAMROOT="${VARCH_OPAM_ROOT}"
