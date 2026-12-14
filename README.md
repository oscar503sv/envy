# Envy

**English** · [Español](README.es.md)

[![Latest release](https://img.shields.io/github/v/release/oscar503sv/envy)](https://github.com/oscar503sv/envy/releases/latest)
[![Core CI](https://github.com/oscar503sv/envy/actions/workflows/ci.yml/badge.svg)](https://github.com/oscar503sv/envy/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

> *Your environments, beautifully organized.*

**Envy is a native GNOME editor for `.env` files.** Change a variable in seconds, keep the environment files of every project one click away, and never worry that your editor reformatted a file or leaked a secret.

![Envy showing the Workspace with a project, its service folders and a .env file open; secret values are masked](data/screenshots/editor.png)

## Why you'll like it

- **Your file stays your file.** Opening and saving without changes gives back exactly the same bytes. Editing a value touches that value only: comments, quotes, spacing, line endings and the BOM stay as they were.
- **Secrets stay off the screen.** Passwords, tokens and keys are masked until you reveal them, so you can share your screen or work in a café without thinking twice.
- **No silent overwrites.** If a script, a teammate's tool or an AI agent changes the file while you edit it, Envy tells you, shows what changed without revealing values, and lets you decide. Saves are verified and keep the file's permissions, such as `0600`.
- **All your projects in one place.** The Workspace lists the `.env`, `.env.*` and `*.env` files of each project and its service folders (`backend/`, `frontend/`…), labels environments, compares a file with its `.env.example` and warns about duplicated keys.
- **Fast when you're in a hurry.** `envy .env` from a terminal or a double-click in GNOME Files, a structured view with search by key, paste blocks of `KEY=value` lines with a preview, undo and redo.
- **Private by design.** No accounts, no cloud, no telemetry, no network access. Envy never executes or expands anything in your files.

| Compare with `.env.example` | Search by key | Dark style |
| --- | --- | --- |
| ![Compare dialog listing the keys missing from the current file, without showing any value](data/screenshots/compare.png) | ![Search for STRIPE narrows the list to two variables whose values stay masked](data/screenshots/search.png) | ![The Workspace in the dark style, with secret values masked](data/screenshots/secrets-dark.png) |

All screenshots use a made-up project; none of the values are real.

## Install

### Flatpak bundle

Download `envy-0.1.0.flatpak` from the [latest release](https://github.com/oscar503sv/envy/releases/latest) and install it. The bundle uses the GNOME runtime from Flathub:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./envy-0.1.0.flatpak
```

A bundle does not update itself; install the next release the same way. A Flathub listing is planned.

### Debian and Ubuntu

For Ubuntu 24.04, Debian 13 or newer, download `envy-editor_0.1.0_amd64.deb` from the [latest release](https://github.com/oscar503sv/envy/releases/latest) and install it:

```sh
sudo apt install ./envy-editor_0.1.0_amd64.deb
```

### Fedora

Download `envy-editor-0.1.0-1.x86_64.rpm` from the [latest release](https://github.com/oscar503sv/envy/releases/latest) and install it:

```sh
sudo dnf install ./envy-editor-0.1.0-1.x86_64.rpm
```

The native packages and the Flatpak use the same application ID, so install only one of them. To check any download, put `SHA256SUMS` next to it and run `sha256sum -c SHA256SUMS --ignore-missing`.

### From source

Envy needs Rust 1.95, GTK 4.14 and libadwaita 1.5 or newer. [CONTRIBUTING.md](CONTRIBUTING.md#building-and-testing) lists the packages for Fedora and Debian/Ubuntu; then run:

```sh
cargo run --locked
```

## Getting started

- **Edit one file:** `envy .env`, double-click a `.env` file in GNOME Files, or use **Open File** from the welcome screen. Each file opens in its own window.
- **Organize your projects:** run `envy` with no arguments and press **Add Project…**. Add service folders to a project to see all its environments together.
- **Several files at once:** `envy .env .env.local`. If Envy is already running, the files open in the same instance, and a file that is already open comes to the front.

Inside the Flatpak sandbox, Envy only sees the files you give it. From a terminal, pass them through the document portal:

```sh
flatpak run --file-forwarding io.github.oscar503sv.Envy @@ .env .env.local @@
```

Or add an alias and end the command with `@@`, for example `envy .env @@`:

```sh
alias envy='flatpak run --file-forwarding io.github.oscar503sv.Envy @@'
```

Envy registers itself for `.env`, `.env.*` and `*.env` files only. Your text editor keeps every other text file and still appears under **Open With**.

## Privacy

- Everything stays on your device. The Flatpak has no network permission at all.
- Values never appear in logs, error messages or Envy's own configuration. The project list stores only paths, names and labels.
- `$VAR`, `${VAR}` and `$(command)` are shown as plain text, never expanded or run.
- Nothing is copied to the clipboard unless you ask. Remember that the clipboard may keep what you copy.

## Good to know

- Envy is a local editor, **not** a remote secrets manager, an IDE or a deployment tool.
- It supports a documented subset of dotenv: `KEY=value`, single and double quotes, multiline values, `export` and comments. Anything else is shown read-only and kept byte for byte. See [the syntax reference](docs/SYNTAX.md).
- Files over 8 MiB or 200,000 lines are not opened, and only local files are supported.
- Detecting external changes is careful but not a lock. The full list is in [known limitations](docs/LIMITATIONS.md).
- The interface is available in English and Spanish.

## Contributing

Bug reports, translations and patches are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), which also explains how to build, test and package Envy. Translations live in [`po/`](po/README.md). **Never include real secrets** in issues, pull requests, screenshots or test fixtures. Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

Found a vulnerability? Please report it privately as described in the [security policy](SECURITY.md) instead of opening an issue.

Changes between versions are listed in the [changelog](CHANGELOG.md).

## License

Envy is free software, released under the [GNU General Public License v3.0 or later](LICENSE).
