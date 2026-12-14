#!/usr/bin/env bash
# Installs a pinned, checksum-verified nfpm into BINDIR.
#
# Usage: scripts/install-nfpm.sh BINDIR
set -euo pipefail

readonly version="2.49.2"
readonly sha256="494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15"
if [[ $# -ne 1 ]]; then
  echo "usage: $0 BINDIR" >&2
  exit 2
fi
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
curl -sSfL -o "${work}/nfpm.tar.gz" \
  "https://github.com/goreleaser/nfpm/releases/download/v${version}/nfpm_${version}_Linux_x86_64.tar.gz"
echo "${sha256}  ${work}/nfpm.tar.gz" | sha256sum --check --quiet
mkdir -p -- "$1"
tar -xzf "${work}/nfpm.tar.gz" -C "$work" nfpm
install -m755 "${work}/nfpm" "$1/nfpm"
