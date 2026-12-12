#!/bin/sh
# Prepares fake test data for the Flatpak manual validation (ENV-T082) and
# records the on-disk state so permissions and contents can be compared after
# each case. Every value is fake and carries the test sentinel.
#
# Usage:
#   scripts/flatpak-manual-setup.sh setup      create the test tree (refuses to overwrite)
#   scripts/flatpak-manual-setup.sh snapshot   print modes, owners, link targets and hashes
#   scripts/flatpak-manual-setup.sh clean      delete the test tree
#
# The tree lives in a visible folder under $HOME because the portal file
# chooser hides dot-folders such as ~/.cache.
set -eu

BASE="${ENVY_FLATPAK_TEST_DIR:-$HOME/EnvyFlatpakTest}"
SENTINEL="ENVY_TEST_SENTINEL_9F2C"

setup() {
    if [ -e "$BASE" ]; then
        echo "error: $BASE already exists; run 'clean' first" >&2
        exit 1
    fi
    umask 077
    mkdir -p "$BASE/demo/api" "$BASE/loose" "$BASE/cli" "$BASE/saveas"

    cat > "$BASE/demo/.env" <<EOF
# Fake data for ENV-T082.
APP_NAME=$SENTINEL
DATABASE_URL=postgres://sentinel.invalid/envy
DATABASE_PASSWORD=$SENTINEL
API_TOKEN=$SENTINEL
EOF
    chmod 600 "$BASE/demo/.env"

    cat > "$BASE/demo/.env.example" <<EOF
APP_NAME=
DATABASE_URL=
DATABASE_PASSWORD=
API_TOKEN=
MISSING_KEY=
EOF
    chmod 644 "$BASE/demo/.env.example"

    cat > "$BASE/demo/.env.production" <<EOF
APP_NAME=$SENTINEL
API_TOKEN=$SENTINEL
EOF
    chmod 400 "$BASE/demo/.env.production"

    cat > "$BASE/demo/real.env" <<EOF
LINKED_TARGET=$SENTINEL
EOF
    chmod 640 "$BASE/demo/real.env"
    ln -s real.env "$BASE/demo/link.env"

    printf 'Not a dotenv file.\n' > "$BASE/demo/notes.txt"

    cat > "$BASE/demo/api/.env" <<EOF
SERVICE_NAME=$SENTINEL
EOF

    cat > "$BASE/loose/standalone.env" <<EOF
STANDALONE=$SENTINEL
EOF
    cat > "$BASE/loose/sibling.env" <<EOF
SIBLING=$SENTINEL
EOF

    cat > "$BASE/cli/good.env" <<EOF
GOOD=$SENTINEL
EOF
    printf 'Plain text, Envy must not be its default app.\n' > "$BASE/cli/notes.txt"

    cat > "$BASE/saveas/source.env" <<EOF
SOURCE=$SENTINEL
EOF
    chmod 600 "$BASE/saveas/source.env"

    echo "Created $BASE"
    snapshot
}

snapshot() {
    if [ ! -d "$BASE" ]; then
        echo "error: $BASE does not exist; run 'setup' first" >&2
        exit 1
    fi
    echo "== $(date -Iseconds) =="
    find "$BASE" -mindepth 1 | sort | while IFS= read -r path; do
        rel="${path#"$BASE"/}"
        if [ -L "$path" ]; then
            printf '%s  link -> %s\n' "$rel" "$(readlink "$path")"
        elif [ -d "$path" ]; then
            printf '%s/  %s\n' "$rel" "$(stat -c '%a %U:%G' "$path")"
        else
            printf '%s  %s inode=%s sha256=%s\n' "$rel" \
                "$(stat -c '%a %U:%G' "$path")" "$(stat -c '%i' "$path")" \
                "$(sha256sum "$path" | cut -c1-16)"
        fi
    done
}

clean() {
    if [ -d "$BASE" ]; then
        chmod -R u+w "$BASE"
        rm -rf -- "$BASE"
        echo "Removed $BASE"
    fi
}

case "${1:-}" in
    setup) setup ;;
    snapshot) snapshot ;;
    clean) clean ;;
    *)
        echo "usage: $0 setup|snapshot|clean" >&2
        exit 2
        ;;
esac
