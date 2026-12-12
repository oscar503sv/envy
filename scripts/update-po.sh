#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
sed -n '/\.rs$/p' po/POTFILES.in > "$work/rust"
sed -n '/\.ui$/p' po/POTFILES.in > "$work/ui"
xgettext --language=Rust --keyword= --keyword=gettext:1 --keyword=ngettext:1,2 \
    --add-comments=Translators: --from-code=UTF-8 --files-from="$work/rust" \
    --package-name=Envy --package-version="$version" --copyright-holder='Envy contributors' \
    --output="$work/messages.pot"
xgettext --language=Glade --join-existing --files-from="$work/ui" \
    --package-name=Envy --package-version="$version" --copyright-holder='Envy contributors' \
    --output="$work/messages.pot"
sed -n '/^data\//p' po/POTFILES.in > "$work/data"
xgettext --join-existing --files-from="$work/data" \
    --package-name=Envy --package-version="$version" --copyright-holder='Envy contributors' \
    --output="$work/messages.pot"
mv "$work/messages.pot" po/envy.pot

while read -r language; do
    case "$language" in ''|\#*) continue ;; esac
    msgmerge --update --backup=none "po/$language.po" po/envy.pot
done < po/LINGUAS
