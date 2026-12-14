#!/usr/bin/env bash
# Builds the x86_64 .deb, .rpm and binary tarball from the current checkout.
# Run it on the oldest supported base (Ubuntu 24.04): the binary links against
# that glibc, GTK 4.14 and libadwaita 1.5, so it also runs on newer systems.
#
# Usage: scripts/build-packages.sh OUTDIR [SOURCE_DIR]
# SOURCE_DIR defaults to this repository; the release workflow passes an older tag.
# Needs cargo, msgfmt, objdump and nfpm on PATH.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 OUTDIR [SOURCE_DIR]" >&2
  exit 2
fi
tools="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
readonly tools
repo_root="$(cd -- "${2:-$tools}" && pwd)"
readonly repo_root
mkdir -p -- "$1"
out="$(cd -- "$1" && pwd)"
readonly out

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "${repo_root}/Cargo.toml" | head -n 1)"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
  echo "error: cannot read a valid version from Cargo.toml" >&2
  exit 1
fi

target_dir="${CARGO_TARGET_DIR:-target}"
# Cargo resolves a relative CARGO_TARGET_DIR from the directory it builds in.
[[ "$target_dir" == /* ]] || target_dir="${repo_root}/${target_dir}"
export CARGO_TARGET_DIR="$target_dir"
(cd -- "$repo_root" && cargo build --release --locked)
binary="${target_dir}/release/envy"

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
readonly stage="${work}/envy-editor-${version}-x86_64"
"${tools}/scripts/stage-install.sh" "$stage" "$binary" "$repo_root"
strip --strip-all "${stage}/usr/bin/envy"
install -Dm644 "${repo_root}/LICENSE" "${stage}/LICENSE"

# nfpm cannot compute shared library dependencies, so the glibc floor comes from
# the newest versioned symbol the binary imports.
glibc="$(objdump -T "${stage}/usr/bin/envy" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -n 1)"
if [[ -z "$glibc" ]]; then
  echo "error: cannot find the glibc symbol versions of the binary" >&2
  exit 1
fi

export ENVY_VERSION="$version" ENVY_GLIBC="$glibc"
cd -- "$stage"
nfpm package --config "${tools}/packaging/linux/nfpm.yaml" --packager deb \
  --target "${out}/envy-editor_${version}_amd64.deb"
nfpm package --config "${tools}/packaging/linux/nfpm.yaml" --packager rpm \
  --target "${out}/envy-editor-${version}-1.x86_64.rpm"
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$work" \
  -czf "${out}/envy-editor-${version}-x86_64.tar.gz" "envy-editor-${version}-x86_64"
echo "Packages for Envy ${version} (glibc >= ${glibc}) in ${out}"
