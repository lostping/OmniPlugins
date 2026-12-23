# Installation and building

## Release packages

All packages end up in `dist/`, each with a `.sha256` file.

| Package | Content | Built with |
|---|---|---|
| `omniplugins-<version>-windows-x64.zip` | the 9 checks for Windows (all but check_journal) | `cargo run -p xtask -- dist` on Windows |
| `omniplugins-<version>-macos-arm64.tar.gz` | the 5 cross-platform checks (released only as `macos-x64` for now) | `cargo run -p xtask -- dist` on macOS |
| `omniplugins-<version>-linux-x64.tar.gz` | the 7 checks for Linux (the 5 cross-platform ones, check_service, check_journal), static (musl) | `packaging/build-linux.sh` |
| `monitoring-plugins-omni_<version>-1_amd64.deb` | same, installed to `/usr/lib/lostping/omniplugins` | `packaging/build-linux.sh` |
| `monitoring-plugins-omni-<version>-1.x86_64.rpm` | same as the .deb | `packaging/build-linux.sh` |

`packaging/build-linux.sh` needs only Docker (or Podman: `CONTAINER=podman`); it builds the
static binaries in `rust:1-alpine` and the .deb/.rpm with nfpm. The Linux packages put the
CheckCommands to `/usr/share/monitoring-plugins-omni/icinga2/omniplugins.conf` and the
documentation to `/usr/share/doc/monitoring-plugins-omni/`.

Built on an ARM64 machine, the packages are for ARM64 (`arm64` or `aarch64` in the name).
`cargo run -p xtask -- dist --target TRIPLE` cross-compiles, e.g. `aarch64-pc-windows-msvc` on
Windows x64 or `x86_64-apple-darwin` on a Mac with Apple silicon.

Releases are reproducible in their inputs: dependencies come from `Cargo.lock` (`--locked`) and
the container images are pinned by digest in `packaging/build-linux.sh`. `cargo deny check`
tests the dependencies for known vulnerabilities, licenses and sources (`deny.toml`).

The version is set once in the workspace `Cargo.toml` (`[workspace.package] version`).

How to hook the checks into Icinga 2 is described in [icinga.md](icinga.md).

## Building from source

```sh
cargo build --release                 # all checks, target/release/
cargo test                            # unit and integration tests
cargo run -p xtask -- icons           # re-render the icons from assets/icons/*.svg
```

Windows binaries get their icon and version information (company lostping.de) embedded
at build time; this needs the Windows SDK resource compiler (`rc.exe`). The C runtime is
linked statically, so no Visual C++ Redistributable is needed on the servers.
