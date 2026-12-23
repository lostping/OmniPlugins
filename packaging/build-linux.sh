#!/bin/sh
# Builds the static Linux release packages into dist/:
#   omniplugins-<version>-linux-x64.tar.gz, monitoring-plugins-omni_<version>-1_amd64.deb,
#   monitoring-plugins-omni-<version>-1.x86_64.rpm, each with a .sha256 file; on an ARM64
#   machine the same for arm64/aarch64.
#
# Needs only docker (or podman: CONTAINER=podman packaging/build-linux.sh). Everything is
# built in containers: rust alpine (musl, static binaries) and goreleaser/nfpm. The images are
# pinned by digest, so a release is always built with exactly these.
set -eu

CONTAINER=${CONTAINER:-docker}
RUST_IMAGE=${RUST_IMAGE:-docker.io/library/rust:1.100.1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32}
NFPM_IMAGE=${NFPM_IMAGE:-docker.io/goreleaser/nfpm:v2.49.0@sha256:9ea46a59c4d055ef7071b22f3520b53e8dad98e18043b2f881b53bd7ffec634e}

case $(uname -m) in
  x86_64) ARCH=amd64 ;;
  aarch64 | arm64) ARCH=arm64 ;;
  *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
esac

cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
[ -n "$VERSION" ] || { echo "cannot read the version from Cargo.toml" >&2; exit 1; }
echo "building version $VERSION for $ARCH"

# Created here, so they belong to the calling user: with Docker running as root the containers
# would create them for root, and the steps below could not write into them.
mkdir -p dist target-alpine/pkg

# Static binaries + tar.gz (xtask dist packs the cross-platform checks on Linux). The image's
# own toolchain is used; rust-toolchain.toml would download the current stable instead.
"$CONTAINER" run --rm -v "$PWD":/src -w /src -e CARGO_TARGET_DIR=/src/target-alpine \
  -v omni-cargo-registry:/usr/local/cargo/registry "$RUST_IMAGE" \
  sh -c 'apk add -q musl-dev && RUSTUP_TOOLCHAIN=$(rustup default | cut -d" " -f1) &&
    export RUSTUP_TOOLCHAIN && cargo run -q --locked --release -p xtask -- dist'

# Debian changelog for this version (required by Debian policy)
{
  echo "monitoring-plugins-omni ($VERSION-1) stable; urgency=medium"
  echo
  echo "  * Release $VERSION of the lostping OmniPlugins."
  echo
  echo " -- lostping.de <packages@lostping.de>  $(LC_ALL=C date -R)"
} | gzip -9n > target-alpine/pkg/changelog.Debian.gz
gzip -9n < CHANGELOG.md > target-alpine/pkg/changelog.gz

# deb and rpm
for packager in deb rpm; do
  "$CONTAINER" run --rm -v "$PWD":/src -w /src -e VERSION="$VERSION" -e ARCH="$ARCH" \
    "$NFPM_IMAGE" \
    package --config packaging/nfpm.yaml --packager "$packager" --target dist/
done

cd dist
for f in monitoring-plugins-omni*"$VERSION"*.deb monitoring-plugins-omni*"$VERSION"*.rpm; do
  sha256sum "$f" > "$f.sha256"
done
ls -l
