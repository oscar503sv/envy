#!/usr/bin/env bash
# Installs the release binary and the desktop integration files under DESTDIR/usr,
# the layout shared by the .deb, the .rpm and the binary tarball.
#
# Usage: scripts/stage-install.sh DESTDIR BINARY [SOURCE_DIR]
# SOURCE_DIR defaults to this repository; the release workflow passes an older tag.
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
  echo "usage: $0 DESTDIR BINARY [SOURCE_DIR]" >&2
  exit 2
fi
readonly app_id="io.github.oscar503sv.Envy"
readonly prefix="$1/usr"
readonly binary="$2"
repo_root="$(cd -- "${3:-$(dirname -- "${BASH_SOURCE[0]}")/..}" && pwd)"
readonly repo_root

install -Dm755 "$binary" "${prefix}/bin/envy"

while read -r lang; do
  case "$lang" in "" | \#*) continue ;; esac
  dir="${prefix}/share/locale/${lang}/LC_MESSAGES"
  install -d "$dir"
  msgfmt --check -o "${dir}/envy.mo" "${repo_root}/po/${lang}.po"
done < "${repo_root}/po/LINGUAS"

install -d "${prefix}/share/applications" "${prefix}/share/metainfo"
msgfmt --desktop --template="${repo_root}/data/${app_id}.desktop" -d "${repo_root}/po" \
  -o "${prefix}/share/applications/${app_id}.desktop"
msgfmt --xml --template="${repo_root}/data/${app_id}.metainfo.xml" -d "${repo_root}/po" \
  -o "${prefix}/share/metainfo/${app_id}.metainfo.xml"
install -Dm644 "${repo_root}/data/${app_id}.mime.xml" "${prefix}/share/mime/packages/${app_id}.xml"
install -Dm644 "${repo_root}/data/icons/hicolor/scalable/apps/${app_id}.svg" \
  "${prefix}/share/icons/hicolor/scalable/apps/${app_id}.svg"
install -Dm644 "${repo_root}/data/icons/hicolor/symbolic/apps/${app_id}-symbolic.svg" \
  "${prefix}/share/icons/hicolor/symbolic/apps/${app_id}-symbolic.svg"
