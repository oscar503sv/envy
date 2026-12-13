# Flatpak packaging

Manifest for the Flatpak build of Envy (`io.github.oscar503sv.Envy`). It is a
JSON manifest because the Cargo vendor list it includes (`cargo-sources.json`)
is itself generated as JSON and JSON avoids a YAML parser in the release
pipeline. `packaging/flatpak/` is the canonical location for local and
release-bundle builds. The Flathub submission manifest is written separately by
the maintainer (decision D-61): Flathub does not accept AI-generated manifests.

## Runtime and toolchain

- Runtime `org.gnome.Platform` / SDK `org.gnome.Sdk`, branch `51` (decision
  D-06). GNOME 51 is the latest branch on Flathub (checked 2026-12-12);
  review it again before submitting.
- SDK extension `org.freedesktop.Sdk.Extension.rust-stable` (`26.08`), whose
  compiler is Rust 1.98.0. `Cargo.toml` declares `rust-version = "1.95"`, so
  the extension satisfies it.
- The extension is added to `PATH` through
  `build-options.append-path`, and the app is built with plain `cargo`
  (Cargo + `build.rs`, decision D-09). No Meson.

## Cargo sources (offline build)

Flathub builds have no network. `cargo-sources.json` contains every crate in
`Cargo.lock` as an archive plus a generated `$CARGO_HOME/config` that redirects
`crates-io` to the vendored directory. The manifest sets
`CARGO_HOME=/run/build/envy/cargo`, which is where the generated sources are
extracted, and the build commands run `cargo --offline` so a missing crate
fails the build instead of silently downloading it.

Regenerate the file after changing `Cargo.lock`:

```sh
scripts/update-cargo-sources.sh
```

The script pins `flatpak-cargo-generator.py` to commit
`9d86d336a39b9af38b86f114b6ce5820fe260f91` (and verifies its SHA-256) of
[flatpak-builder-tools](https://github.com/flatpak/flatpak-builder-tools) and
installs `aiohttp`, `PyYAML` and `tomlkit` into a throwaway virtualenv under
`$XDG_CACHE_HOME/envy-cargo-sources` (never into the system Python).

`scripts/check-cargo-sources.py` checks that `cargo-sources.json` vendors
exactly the crates in `Cargo.lock` with the same checksums. CI runs it, so a
stale or tampered regeneration fails without having to trust the generator.

## finish-args

Every permission is listed here with its purpose; no other permission is
requested.

| Permission | What it allows | Why Envy needs it |
|---|---|---|
| `--share=ipc` | Shares the host IPC namespace (System V IPC, POSIX message queues); host SysV segments become visible according to their permissions | Required by X11/MIT-SHM so GTK can render when it falls back to X11; standard for GTK apps. |
| `--socket=wayland` | Wayland socket | Shows the window on Wayland, the primary GNOME session. |
| `--socket=fallback-x11` | X11 socket, only when Wayland is unavailable | Lets the app start on X11 sessions without requesting X11 unconditionally. |
| `--device=dri` | Direct Rendering Infrastructure devices | Lets GTK 4 use the GPU; without it GTK falls back to software rendering. |

There is intentionally **no** `--filesystem` permission of any kind and no
network (`--share=network` is not set). File access goes exclusively through
the document portal: the file chooser, the persisted folder reference and
`flatpak run --file-forwarding` (decision D-19, conditions 1 and 10). The
FileChooser and Documents portals need no `--talk-name` entry. See
`docs/planning/spikes/ENV-T054-flatpak-portals.md` for the evidence.

## Desktop entry, AppStream metadata and icons

`data/` holds the desktop entry, the AppStream metainfo, the shared-mime-info
package and the scalable and symbolic icons; the manifest installs them into
`/app/share`. `tests/app_metadata.rs` keeps the app ID, icon names, MIME globs
and manifest paths in sync. CI runs `desktop-file-validate` and
`appstreamcli validate --no-net` on them.

## Build and run

```sh
flatpak-builder --user --install --force-clean \
  --state-dir="$HOME/.cache/envy-flatpak/state" \
  "$HOME/.cache/envy-flatpak/build" \
  packaging/flatpak/io.github.oscar503sv.Envy.json

flatpak run io.github.oscar503sv.Envy
```

The manifest uses `type: dir` with `path: ../..` so builds read the working
tree; the release bundle is built from a checkout of the release tag. Flathub
needs a public source instead, so the submission manifest uses a git source
pinned to the release tag and commit.

Open a file through the portal (required in the sandbox; a plain host path is
not visible):

```sh
flatpak run --file-forwarding io.github.oscar503sv.Envy @@ "$PWD/.env" @@
```

## Linting

`flatpak-builder-lint` ships in the `org.flatpak.Builder` Flatpak. Build the
repository the way Flathub does, with mirrored screenshots and full URLs in
the AppStream catalog, then lint all four targets. Run the commands from the
repository root:

```sh
flatpak install --user flathub org.flatpak.Builder
flatpak run org.flatpak.Builder --user --force-clean \
  --state-dir="$HOME/.cache/envy-flatpak/state" \
  --repo="$HOME/.cache/envy-flatpak/repo" \
  --mirror-screenshots-url=https://dl.flathub.org/media/ \
  --compose-url-policy=full \
  "$HOME/.cache/envy-flatpak/build" \
  packaging/flatpak/io.github.oscar503sv.Envy.json

lint() { flatpak run --command=flatpak-builder-lint org.flatpak.Builder "$@"; }
lint manifest packaging/flatpak/io.github.oscar503sv.Envy.json
lint appstream data/io.github.oscar503sv.Envy.metainfo.xml
lint builddir "$HOME/.cache/envy-flatpak/build"
lint repo "$HOME/.cache/envy-flatpak/repo"
```

Without the two screenshot options the `builddir` and `repo` checks report
`appstream-external-screenshot-url` and `appstream-remote-icon-not-mirrored`.
The screenshots are downloaded from `main`, so they must be pushed first. The
Flathub requirements and their status are listed in
[`docs/testing/FLATHUB_REQUIREMENTS.md`](../../docs/testing/FLATHUB_REQUIREMENTS.md).

## Sources and build hygiene

`target/`, `.git/`, `.flatpak-builder/`, `.cache/`, `.claude/` and a root `.env` are skipped by the `dir` source and
`.flatpak-builder/` is ignored by Git. Build directories and state stay outside
the repository.
