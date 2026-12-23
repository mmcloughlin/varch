# Contributing

## Setup

### System Prerequisites

On macOS, install system dependencies with [Homebrew](https://brew.sh):

```sh
brew install bash coreutils gnu-tar wget gmp pkgconf
```

On Debian or Ubuntu:

```sh
sudo apt install build-essential libgmp-dev pkg-config wget
```

### Tools

With [rustup](https://rustup.rs), install the required Rust toolchain from
the repository root:

```sh
rustup toolchain install
```

The other build tools, such as Verus and LLVM, are managed with
[mise-en-place](https://mise.jdx.dev/). Install
[mise](https://mise.jdx.dev/getting-started.html), and then from the repository
root:

```sh
mise trust
mise install
```

We also recommend you [activate mise in your
shell](https://mise.jdx.dev/getting-started.html#activate-mise), making all
tools available on `PATH` when you enter the project repository. Otherwise, you
can run a command under `mise exec -- ...` to provide access to the tools
environment.

### Build

Run the build:

```sh
./build/build.sh
```

The first run downloads Arm's architecture data and builds third-party tools
from source, and takes 20 minutes or more. The build keeps its working files
under `VARCH_SHARED_DIR`, which defaults to `biasm` in the [XDG cache
directory](https://specifications.freedesktop.org/basedir/), usually
`~/.cache/biasm`.
