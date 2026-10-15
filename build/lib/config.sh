# Build configuration.

# Repository root.
#
# The physical path, so that reaching a checkout through a symlink cannot give
# it a second identity.
BIASM_REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"

# Strict mode, under which a check that would warn fails instead.
#
# CI runs in strict mode.
BIASM_STRICT="${BIASM_STRICT:-${CI:+1}}"

# GNU tools.
#
# Homebrew installs them under g-prefixed names on macOS.
BIASM_TAR="$(command -v gtar || echo tar)"
BIASM_SHA256SUM="$(command -v gsha256sum || echo sha256sum)"
BIASM_MKTEMP="$(command -v gmktemp || echo mktemp)"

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
BIASM_CHECKOUT_NAME="$(basename "${BIASM_REPO_ROOT}")"
BIASM_CHECKOUT_HASH="$(printf '%s' "${BIASM_REPO_ROOT}" | "${BIASM_SHA256SUM}" | cut -d ' ' -f 1)"
BIASM_CHECKOUT_ID="${BIASM_CHECKOUT_NAME}-${BIASM_CHECKOUT_HASH:0:8}"

# Inputs shared by every checkout, defaulting to an XDG cache location.
#
# These are downloaded or built from pinned sources, so they hold the same
# bytes wherever they are built from.
BIASM_SHARED_DIR="${BIASM_SHARED_DIR:-${XDG_CACHE_HOME:-${HOME}/.cache}/biasm}"

BIASM_CACHE_DIR="${BIASM_SHARED_DIR}/cache"
BIASM_DATA_DIR="${BIASM_SHARED_DIR}/data"
BIASM_DOC_DIR="${BIASM_SHARED_DIR}/doc"
BIASM_TOOLS_DIR="${BIASM_SHARED_DIR}/tools"

# Output derived by this checkout, private to it.
#
# Bundling replaces the ASL directory wholesale, so checkouts sharing one
# overwrite each other's.
BIASM_BUILD_DIR="${BIASM_BUILD_DIR:-${BIASM_SHARED_DIR}/build/${BIASM_CHECKOUT_ID}}"

BIASM_ASL_DIR="${BIASM_BUILD_DIR}/asl"
BIASM_BPF_BUILD_DIR="${BIASM_BUILD_DIR}/bpf"
BIASM_TMP_DIR="${BIASM_BUILD_DIR}/tmp"

# Install prefix for internal tools.
BIASM_PREFIX="${BIASM_BUILD_DIR}/prefix"

# External assembler LLVM driver.
BIASM_EXTASM_LLVM_PATH="${BIASM_PREFIX}/bin/extasm-llvm"

# Data configuration for AArch64 architecture.
BIASM_AARCH64_DATA_DIR="${BIASM_DATA_DIR}/aarch64"
BIASM_SPEC_RELEASE="2026-06"

BIASM_ISA_DATA_NAME="isa"
BIASM_ISA_SPEC_NAME="ISA_A64_xml_A_profile-${BIASM_SPEC_RELEASE}"
BIASM_ISA_SPEC_SHA256="63a01a1696483bbe2edfef9e0f0cd053d6c1c619ec0587876cb7a60bb344f354"
BIASM_ISA_DATA_PATH="${BIASM_AARCH64_DATA_DIR}/${BIASM_ISA_DATA_NAME}/${BIASM_ISA_SPEC_NAME}"

BIASM_AARCHMRS_DATA_NAME="aarchmrs"
BIASM_AARCHMRS_SPEC_NAME="AARCHMRS_OPENSOURCE_A_profile_FAT-${BIASM_SPEC_RELEASE}"
BIASM_AARCHMRS_SPEC_SHA256="fe458c521745cc2d07244c416106add69ae8faa12fa3da8aad34fa76ab29399a"
BIASM_AARCHMRS_DATA_PATH="${BIASM_AARCH64_DATA_DIR}/${BIASM_AARCHMRS_DATA_NAME}"

BIASM_FEATURES_DATA_NAME="features"
BIASM_FEATURES_SPEC_NAME="AARCHMRS_A_profile_FAT-${BIASM_SPEC_RELEASE}"
BIASM_FEATURES_SPEC_SHA256="c9a187b6a0da7674f1628bb10d0987ac3e83dffddab4f3aea92790b7b057fc67"
BIASM_FEATURES_DATA_PATH="${BIASM_AARCH64_DATA_DIR}/${BIASM_FEATURES_DATA_NAME}/${BIASM_FEATURES_SPEC_NAME}"

BIASM_SYSREG_DATA_NAME="sysreg"
BIASM_SYSREG_SPEC_NAME="SysReg_xml_A_profile_FAT-${BIASM_SPEC_RELEASE}"
BIASM_SYSREG_SPEC_SHA256="a2c13d741e608272db0cba36d651ac0401a3905ff70c2166f7b337c2274bf0e9"
BIASM_SYSREG_DATA_PATH="${BIASM_AARCH64_DATA_DIR}/${BIASM_SYSREG_DATA_NAME}/${BIASM_SYSREG_SPEC_NAME}"

# Data configuration for BPF architecture.
BIASM_BPF_DATA_DIR="${BIASM_DATA_DIR}/bpf"

# IANA BPF Instructions registry (id bpf-instructions, updated 2024-11-22).
#
# IANA has made superficial edits since without changing the registry's updated
# date. The digest pins the file as served on 2026-10-13.
BIASM_BPF_REGISTRY_URL="https://www.iana.org/assignments/bpf-instructions/bpf-instructions.xml"
BIASM_BPF_REGISTRY_SHA256="82e0104d3e38407de99d7762d273148b2777ad56c9b73748c61424a497f1ceac"
BIASM_BPF_REGISTRY_PATH="${BIASM_BPF_DATA_DIR}/bpf-instructions.xml"

# RFC 9669, the BPF instruction set specification, as published XML.
BIASM_BPF_RFC_XML_URL="https://www.rfc-editor.org/rfc/rfc9669.xml"
BIASM_BPF_RFC_XML_SHA256="cfb0f343f92064b80c256ee938ffe695f0d0182b42a874658a2e8d9b35674138"
BIASM_BPF_RFC_XML_PATH="${BIASM_BPF_DATA_DIR}/rfc9669.xml"

# The same document in the text form the RFC Editor renders for reference.
BIASM_BPF_RFC_TEXT_URL="https://www.rfc-editor.org/rfc/rfc9669.txt"
BIASM_BPF_RFC_TEXT_SHA256="54f2d19798d73937befd63ebf7fa65f1a2f1d4a5be29404fb641ca73bb8a1469"
BIASM_BPF_RFC_TEXT_PATH="${BIASM_BPF_DATA_DIR}/rfc9669.txt"

# Tools dependencies.
#
# The opam root is keyed by version, since an upgrade can change the root
# format that older versions then refuse.
BIASM_OPAM_VERSION="2.6.1"
BIASM_OPAM_ROOT="${BIASM_TOOLS_DIR}/opam-${BIASM_OPAM_VERSION}"
BIASM_OCAML_VERSION="5.3.0"

# herdtools7, providing the ASL reference implementation in asllib.
BIASM_HERDTOOLS7_SHA="4101bc614642b3456f1ca9e3f5fd1c39f538c561"
BIASM_HERDTOOLS7_SHA256="b515096296007559853ea087403f8f800f1756e9b523a22276bc8d737d883dae"
BIASM_HERDTOOLS7_DIR="${BIASM_TOOLS_DIR}/herdtools7-${BIASM_HERDTOOLS7_SHA}"
BIASM_HERDTOOLS7_SRC="${BIASM_HERDTOOLS7_DIR}/src"
BIASM_HERDTOOLS7_PREFIX="${BIASM_HERDTOOLS7_DIR}/prefix"
BIASM_ASLREF_PATH="${BIASM_HERDTOOLS7_PREFIX}/bin/aslref"

# bpf_conformance, the BPF conformance suite (main after release v0.0.7).
BIASM_BPF_CONFORMANCE_SHA="5feac6e60e177e543524344c381f70ee1e4169d0"
BIASM_BPF_CONFORMANCE_SHA256="37eb32d159789e7c55f44caf98e21714028c13c649f51804ea6e696a8edf507a"
BIASM_BPF_CONFORMANCE_DIR="${BIASM_TOOLS_DIR}/bpf-conformance-${BIASM_BPF_CONFORMANCE_SHA}"
BIASM_BPF_CONFORMANCE_SRC="${BIASM_BPF_CONFORMANCE_DIR}/src"

# The tests exported from the BPF conformance suite.
BIASM_BPF_CONFORMANCE_PATH="${BIASM_BPF_BUILD_DIR}/conformance.jsonl"

# Arm's ASL documents, from the Arm documentation service.
#
# A resource id names one file of one document version, and comes from the
# documentation service API at
# https://documentation-service.arm.com/documentation/<docid>/<version>.

# Architecture Specification Language Reference (docid ddi0626, version 00eac2).
BIASM_ASL_REFERENCE_RESOURCE_ID="6a5fe5e3232dfa7a5117f4f4"
BIASM_ASL_REFERENCE_SHA256="f0bc7db337e89cb8e5559132c32a49929fc9f508a326cb80ab00dccce0493d63"
BIASM_ASL_REFERENCE_PATH="${BIASM_DOC_DIR}/asl-reference.pdf"

# Architecture Specification Language Readers' Guide (docid 111069, version ba).
BIASM_ASL_READERS_GUIDE_RESOURCE_ID="6a9a7cc912eca449e8068e38"
BIASM_ASL_READERS_GUIDE_SHA256="58fc5f893e1ceea04e733341de1a3e47a50d15dd7575e2ee2c4180407e8d0f13"
BIASM_ASL_READERS_GUIDE_PATH="${BIASM_DOC_DIR}/asl-readers-guide.pdf"

# The typed tree exported from the ASL bundle.
BIASM_ASL_EXPORT_PATH="${BIASM_ASL_DIR}/export.jsonl"

# The target machine profile.
BIASM_ASL_PROFILE_PROCESSOR_PATH="${BIASM_REPO_ROOT}/asl/profile/processor.asl"
BIASM_ASL_PROFILE_IMPLEMENTATION_PATH="${BIASM_REPO_ROOT}/asl/profile/implementation.asl"
BIASM_ASL_PROFILE_STATE_PATH="${BIASM_REPO_ROOT}/asl/profile/state.asl"
BIASM_ASL_PROFILE_STATE_TABLE_PATH="${BIASM_REPO_ROOT}/asl/profile/state.json"
BIASM_ASL_PROFILE_OVERRIDE_PATH="${BIASM_REPO_ROOT}/asl/profile/override.asl"

# Target architecture directories.
BIASM_ARCH_DIR="${BIASM_REPO_ROOT}/arch"
BIASM_AARCH64_SPEC_DIR="${BIASM_ARCH_DIR}/aarch64/spec"
BIASM_BPF_SPEC_DIR="${BIASM_ARCH_DIR}/bpf/spec"

# Exported configuration.
export BIASM_STRICT
export BIASM_ASLREF_PATH
export BIASM_EXTASM_LLVM_PATH
export BIASM_ISA_DATA_PATH
export BIASM_AARCHMRS_DATA_PATH
export BIASM_FEATURES_DATA_PATH
export BIASM_SYSREG_DATA_PATH
export BIASM_BPF_DATA_DIR
export BIASM_BPF_REGISTRY_PATH
export BIASM_BPF_RFC_XML_PATH
export BIASM_BPF_RFC_TEXT_PATH
export BIASM_BPF_CONFORMANCE_PATH
export BIASM_ASL_DIR
export BIASM_ASL_EXPORT_PATH
export BIASM_ASL_PROFILE_PROCESSOR_PATH
export BIASM_ASL_PROFILE_IMPLEMENTATION_PATH
export BIASM_ASL_PROFILE_STATE_PATH
export BIASM_ASL_PROFILE_STATE_TABLE_PATH
export BIASM_ASL_PROFILE_OVERRIDE_PATH
export BIASM_ASL_REFERENCE_PATH
export BIASM_ASL_READERS_GUIDE_PATH
export BIASM_AARCH64_SPEC_DIR
export BIASM_BPF_SPEC_DIR

# Dedicated opam root for this project.
export OPAMROOT="${BIASM_OPAM_ROOT}"
