# Envy

**English** · [Español](README.es.md)

> *Your environments, beautifully organized.*

Envy is a local-first, GNOME-native editor for dotenv (`.env`) files. Open a file and change a variable in seconds, or keep the environment files of all your projects one click away, without opening an IDE and without Envy reformatting your file.

![Envy showing the Workspace with a project, its service folders and a .env file open; secret values are masked](data/screenshots/editor.png)

> **Status: in development, approaching v0.1.0.** Quick Edit and the Workspace work end to end. `envy .env` opens a file in a structured editor with search, editing, undo and redo, masking of secret-looking values, conflict handling and safe saving. The Workspace lists the dotenv files of your projects and service folders, edits them in the same window, shows environment labels, compares a file with its `.env.example` and warns about duplicated keys. The interface is available in English and Spanish, and Envy can be built and installed as a Flatpak from source. There are no published packages yet. The product requirements, technical design and the v0.1.0 delivery plan are in [`docs/`](docs/). The first release, v0.1.0, is estimated for March 2027.

## Screenshots

| Compare with `.env.example` | Search by key | Dark style |
| --- | --- | --- |
| ![Compare dialog listing the keys missing from the current file, without showing any value](data/screenshots/compare.png) | ![Search for STRIPE narrows the list to two variables whose values stay masked](data/screenshots/search.png) | ![The Workspace in the dark style, with secret values masked](data/screenshots/secrets-dark.png) |

All screenshots use a made-up project; none of the values are real.

## Why Envy

Changing a single variable shouldn't require an IDE. General-purpose text editors don't give you a structured view of assignments, protect secrets on screen, organize files by project or warn you when another process (a script, a teammate's tool or an AI agent) changes the file you are editing.

Envy aims to do exactly that, and nothing more: it is **not** a remote secrets manager, an IDE or a deployment tool.

## Features (v0.1.0)

**Quick Edit**: `envy .env` from a terminal, or open any file from the file chooser.

- Structured view of assignments, with search by key.
- Edit unquoted, single-quoted, double-quoted and multiline values.
- Add and remove keys, paste blocks of `KEY=value` lines with a preview, copy a value or the whole document.
- Undo and redo.
- Secret-looking values (passwords, tokens, keys) hidden on screen until you reveal them.

**Workspace**: register local project folders and their service subfolders (`backend/`, `frontend/`…).

- See every `.env`, `.env.*` and `*.env` file of a project without browsing the file system.
- Open and edit files in the Workspace window. Each file lives in a single window, and closing the Workspace asks once about every modified file.
- Environment labels (development, staging, production) shown as text, not only as color, and correctable by hand.
- Compare a file with its `.env.example` and add missing keys.
- Warnings for duplicated keys.

**File safety**, in both modes:

- **Lossless:** opening and saving without changes produces exactly the same bytes. Editing a value changes only that value, never comments, quoting, spacing, line endings or the BOM.
- **External changes:** if the file changes on disk and you have no local edits, Envy reloads it. If you do have local edits, Envy shows a conflict and never discards either version without your explicit decision.
- **Safe saving:** conditional replacement with post-write verification, file permissions preserved (e.g. `0600`), no silent overwrites and no backup copies of your secrets.
- **Symbolic links** are never replaced by regular files.

## Privacy

- Everything stays on your device: no accounts, no cloud, no sync, no telemetry.
- Variable values are never written to logs, error messages or Envy's own configuration. The project catalog stores only paths, names and labels.
- Envy never executes or expands anything: `$VAR`, `${VAR}` and `$(command)` are shown as literal text.
- Copying to the clipboard only happens when you ask for it. Keep in mind that the clipboard may retain secrets.

## Known limitations

**Editing**

- Masking only applies to variable values: values inside comments and unparsed lines stay visible.
- Envy refuses to open files larger than 8 MiB or with more than 200,000 lines.
- Undo keeps the last 1,000 changes of each file. Very large values can make that history use a lot of memory.
- Envy only opens local files. Remote locations such as `sftp://` or `smb://` are rejected, so Envy never has to watch them for changes.

**Saving**

- Detecting external changes is best-effort, not locking. Envy checks the file right before replacing it, but a program that writes in the instant between that check and the replacement can have its change overwritten.
- Envy saves by writing a new file and renaming it over the old one, so the file gets a new inode. Owner, group and permissions are kept. Other extended attributes are not copied; if a save would change the file's ACL or SELinux label, Envy reports an error instead of claiming success.
- Envy will not save in place when that cannot be done safely: symbolic links, files with hard links, files owned by another user or group, and files in folders that other users can write to (unless the folder has the sticky bit, like `/tmp`). Save is blocked and Save As is offered instead.
- When a file is replaced externally by renaming (as Vim does), opening that path again opens a new window instead of focusing the window that shows the conflict.
- The notice for a file opened through a symbolic link does not say which link was used, and opening a second link to the same file replaces the notice without any visible change.

**Workspace**

- The Workspace only lists the files directly inside a project folder and its service folders; it never browses subfolders.
- If a registered folder is on an unresponsive mount (for example a disconnected network or FUSE share), its listing gives up after a few seconds and shows a notice with "Try Again"; the other folders keep working. Envy scans at most four folders at a time, so with four unresponsive mounts the remaining folders wait until those time out.
- The comparison with `.env.example` refreshes when you return to the Envy window, not while it stays focused.

**Flatpak**

- The sandbox only sees the folders and files you choose. Opening a single file does not give access to the files next to it, so comparing with `.env.example` needs the folder added as a project.
- Changes made outside the sandbox are detected by checking the file when the window regains focus and periodically while it is open, not instantly.
- If a project folder is deleted and created again, or its access is revoked, Envy cannot tell the two cases apart: both show the same message, and "Choose Folder…" recovers the project. Removing a project from Envy does not revoke the sandbox's access to it; you can do that in GNOME Settings › Apps.
- The SELinux label of a file cannot be checked inside the sandbox. A file in a shared folder with its own label (for example `container_file_t`) may get the folder's default label after a save from the Flatpak.
- A symbolic link opened as a single file reaches Envy already resolved by the document portal, so Envy edits the target and shows no link notice.

**Other**

- The interface is translated into Spanish only. Translations into other languages are welcome.

## Supported syntax

Envy supports a documented subset of dotenv:

- `KEY=value`, `KEY='value'`, `KEY="value"` and quoted values spanning several lines.
- An optional `export` prefix.
- Comment lines (`# …`) and trailing comments (` # …`, preceded by whitespace).
- Double quotes recognize `\\`, `\"`, `\n`, `\r` and `\t`. Single quotes are fully literal.

Anything outside the subset is shown read-only as "unsupported syntax" and preserved byte for byte. The full rules are in [`docs/SYNTAX.md`](docs/SYNTAX.md).

## Installation

No published packages yet. v0.1.0 will be distributed as a Flatpak, with a submission to Flathub after the release. Until then you can build and install the Flatpak from source (see below) or run Envy with Cargo.

### Opening files from GNOME Files

Envy registers the `application/x-dotenv` file type for `.env`, `.env.*` and `*.env` files (the match ignores case, so `.ENV` counts too). Double-clicking one of those files in GNOME Files opens it in Envy. Envy never claims plain text files in general: `.txt` files, `.envrc` and other text files keep their current default application. Because `application/x-dotenv` is a kind of plain text, your text editor still appears under **Open With** for `.env` files.

### Command line

```text
envy [FILE…]
```

- `envy .env` opens the file in a Quick Edit window. `envy .env .env.local` opens each file in its own window. With no arguments, Envy opens the Workspace.
- If Envy is already running, the files open in the running instance. A file that is already open is brought to the front instead of being opened twice.
- If some files cannot be opened, Envy shows a single dialog that lists each distinct reason once; with two or more failures, its title gives the number of files. The dialog never shows file names or paths.
- `envy --help` lists the options. `envy --version` prints the version and exits without opening a window.

The Flatpak sandbox only sees the files you give it, so pass them through the document portal with `--file-forwarding`:

```sh
flatpak run --file-forwarding io.github.oscar503sv.Envy @@ .env .env.local @@
```

Paths outside the `@@ … @@` markers are not forwarded, and the sandbox cannot open them. To keep typing `envy`, add an alias to your shell configuration:

```sh
alias envy='flatpak run --file-forwarding io.github.oscar503sv.Envy @@'
```

With that alias, end the command with `@@`, for example `envy .env @@`. Opening from GNOME Files and from the file chooser goes through the portal automatically.

`--file-forwarding` only forwards files that exist: if any file in the list is missing, `flatpak` stops with an error before Envy starts, so the grouped dialog above only appears with a native build.

## Building from source

Stack:

- Rust 1.95 or newer, edition 2024 (`rust-toolchain.toml` pins the toolchain for `rustup`)
- GTK 4.14 and libadwaita 1.5 or newer
- GNU gettext for translations (`gettext-rs` with the system libintl)
- Gio for file access and monitoring; saving uses descriptor-based writes through `libc` (atomic rename with post-write verification)
- Cargo with `build.rs` as the build system
- Flatpak with the GNOME 51 runtime

Install the development packages for GLib/Gio, GTK 4.14 and libadwaita 1.5 or newer, plus GNU gettext. On Fedora, install `glib2-devel gtk4-devel libadwaita-devel gettext`. On Debian/Ubuntu, install `libglib2.0-dev libgtk-4-dev libadwaita-1-dev gettext`. If you don't have Rust yet, install [rustup](https://rustup.rs) (on Fedora, `sudo dnf install rustup` and then `rustup-init`); the first Cargo command in the repository downloads the pinned toolchain. You also need a C compiler and linker (`gcc` on Fedora, `build-essential` on Debian/Ubuntu). Build and launch Envy with `cargo run --locked`. A Cargo build shows the interface in English; to try the Spanish translation, follow [`po/README.md`](po/README.md).

Some tests need extra tools:

- The ACL tests use `setfacl` from the `acl` package and skip the ACL fixtures when it is missing. Set `ENVY_REQUIRE_FIXTURES=acl` to require them, as CI does.
- The translation test compiles `po/es.po` with `msgfmt` and needs the `es_ES.UTF-8` locale (`glibc-langpack-es` on Fedora, `locale-gen es_ES.UTF-8` on Debian/Ubuntu).
- CI also validates the desktop entry and the AppStream metadata with `desktop-file-validate` and `appstreamcli` (`desktop-file-utils` and `appstream` packages).
- The supply-chain check requires cargo-deny.

```sh
cargo build --locked
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --bin envy -- --ignored   # GTK tests; needs a display
cargo test --locked --doc
cargo deny check
```

To measure performance with synthetic files (fake values only), follow [`docs/testing/PERFORMANCE_BASELINE.md`](docs/testing/PERFORMANCE_BASELINE.md): `scripts/gen-synthetic-env.py` generates the files, and the `perf_baseline` and `perf_ui` examples time them in release mode.

### Flatpak

The manifest is in [`packaging/flatpak/`](packaging/flatpak/). With `flatpak-builder` and the GNOME 51 SDK and the `rust-stable` SDK extension installed:

```sh
flatpak-builder --user --install --force-clean \
  --state-dir="$HOME/.cache/envy-flatpak/state" \
  "$HOME/.cache/envy-flatpak/build" \
  packaging/flatpak/io.github.oscar503sv.Envy.json
flatpak run io.github.oscar503sv.Envy
```

Inside the sandbox Envy only sees the files you give it through the document portal. [Command line](#command-line) explains how to open files from a terminal.

The build is offline: after changing `Cargo.lock`, regenerate `packaging/flatpak/cargo-sources.json` with `scripts/update-cargo-sources.sh`. The permissions and their reasons are explained in [`packaging/flatpak/README.md`](packaging/flatpak/README.md).

### Translations

Source strings are in English. The catalogs are in [`po/`](po/), and [`po/README.md`](po/README.md) explains how to update the template and add or review a translation.

## Documentation

- [Product requirements (PRD)](docs/PRD.md)
- [Technical design](docs/TECHNICAL_DESIGN.md)
- [Supported dotenv syntax](docs/SYNTAX.md)
- [Safe-save test matrix](docs/testing/SAVE_SAFETY_MATRIX.md)
- [Manual test script](docs/testing/MANUAL_TESTS.md), [Quick Edit defect log](docs/testing/QUICK_EDIT_DEFECTS.md) and [Workspace defect log](docs/testing/WORKSPACE_DEFECTS.md)
- [Accessibility audit](docs/testing/A11Y_AUDIT.md)
- [Performance baseline](docs/testing/PERFORMANCE_BASELINE.md)
- [Changelog](CHANGELOG.md) and [release checklist](docs/release/RELEASE_CHECKLIST.md)
- [v0.1.0 planning](docs/planning/): roadmap, sprint plan, backlog, milestones, risks, decisions and definition of done

The design and planning documents are written in Spanish.

## Contributing

Contributions are welcome once the foundation is in place. Read [CONTRIBUTING.md](CONTRIBUTING.md) first. **Never include real secrets** in issues, pull requests, screenshots or test fixtures.

## License

Envy is free software, released under the [GNU General Public License v3.0 or later](LICENSE) (`GPL-3.0-or-later`).
