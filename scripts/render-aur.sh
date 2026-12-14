#!/usr/bin/env bash
# Writes the AUR PKGBUILDs for a release, with the checksums of its assets.
#
# Usage: scripts/render-aur.sh VERSION SOURCE_TARBALL BINARY_TARBALL OUTDIR
# Creates OUTDIR/envy-editor/PKGBUILD and OUTDIR/envy-editor-bin/PKGBUILD.
set -euo pipefail

if [[ $# -ne 4 ]]; then
  echo "usage: $0 VERSION SOURCE_TARBALL BINARY_TARBALL OUTDIR" >&2
  exit 2
fi
readonly version="$1" out="$4"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  # pacman versions cannot contain hyphens, so pre-releases are not published to AUR.
  echo "error: ${version} is not a plain X.Y.Z version" >&2
  exit 1
fi
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
readonly repo_root
source_sha="$(sha256sum -- "$2" | cut -d ' ' -f 1)"
binary_sha="$(sha256sum -- "$3" | cut -d ' ' -f 1)"

for pkg in envy-editor envy-editor-bin; do
  mkdir -p -- "${out}/${pkg}"
  sed -e "s/@VERSION@/${version}/" \
    -e "s/@SOURCE_SHA256@/${source_sha}/" \
    -e "s/@BINARY_SHA256@/${binary_sha}/" \
    "${repo_root}/packaging/aur/${pkg}/PKGBUILD.in" > "${out}/${pkg}/PKGBUILD"
done
