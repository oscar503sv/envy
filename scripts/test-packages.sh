#!/usr/bin/env bash
# Installs the packages from scripts/build-packages.sh in clean Ubuntu, Fedora and
# Arch containers, builds both AUR packages, and checks that each installed Envy starts.
#
# Usage: scripts/test-packages.sh DIST [VERSION]
# DIST must hold the .deb, the .rpm, the binary tarball and envy-VERSION.tar.gz.
# VERSION defaults to the one in Cargo.toml.
# Set CONTAINER_ENGINE=podman to use Podman instead of Docker.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 DIST [VERSION]" >&2
  exit 2
fi
engine="${CONTAINER_ENGINE:-docker}"
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
dist="$(cd -- "$1" && pwd)"
version="${2:-$(sed -n 's/^version = "\(.*\)"$/\1/p' "${repo_root}/Cargo.toml" | head -n 1)}"
readonly engine repo_root dist version

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
mkdir -p -- "${work}/aur"
if [[ "$version" != *-* ]]; then
  "${repo_root}/scripts/render-aur.sh" "$version" "${dist}/envy-${version}.tar.gz" \
    "${dist}/envy-editor-${version}-x86_64.tar.gz" "${work}/aur"
fi
chmod -R a+rX "$work"

# --version runs before GTK starts, so it works without a display.
run() {
  "$engine" run --rm -v "${dist}:/dist:ro,z" -v "${work}/aur:/aur:ro,z" "$1" bash -euxo pipefail -c "$2"
}

echo "== Ubuntu 24.04 (.deb)"
run docker.io/library/ubuntu:24.04 '
  export DEBIAN_FRONTEND=noninteractive
  # The minimal image tells dpkg to skip translations; the test needs them.
  rm -f /etc/dpkg/dpkg.cfg.d/excludes
  apt-get update -qq
  apt-get install -y -qq /dist/envy-editor_*_amd64.deb >/dev/null
  envy --version
  test -f /usr/share/locale/es/LC_MESSAGES/envy.mo
  test -f /usr/share/applications/io.github.oscar503sv.Envy.desktop'

echo "== Fedora (.rpm)"
run registry.fedoraproject.org/fedora:latest '
  dnf install -y -q /dist/envy-editor-*.x86_64.rpm
  envy --version
  rpm -V envy-editor'

if [[ "$version" == *-* ]]; then
  echo "Pre-releases are not published to the AUR; skipping Arch Linux."
  exit 0
fi

echo "== Arch Linux (AUR)"
# shellcheck disable=SC2016 # The variables expand inside the container.
run docker.io/library/archlinux:latest '
  # The image tells pacman to skip translations; the test needs them.
  sed -i "/^NoExtract/d" /etc/pacman.conf
  pacman -Syu --noconfirm --needed -q --disable-download-timeout base-devel cargo gettext gtk4 libadwaita >/dev/null
  useradd -m builder
  cp -r /aur /home/builder/aur
  cp /dist/envy-editor-*-x86_64.tar.gz /home/builder/aur/envy-editor-bin/
  cp /dist/envy-[0-9]*.tar.gz /home/builder/aur/envy-editor/
  chown -R builder: /home/builder/aur
  for pkg in envy-editor-bin envy-editor; do
    su builder -c "cd ~/aur/${pkg} && makepkg --noconfirm --cleanbuild"
    pacman -U --noconfirm /home/builder/aur/${pkg}/${pkg}-*.pkg.tar.zst
    envy --version
    test -f /usr/share/locale/es/LC_MESSAGES/envy.mo
    pacman -R --noconfirm "${pkg}"
  done'
echo "All packages installed and started."
