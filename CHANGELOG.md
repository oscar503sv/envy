# Changelog

All notable changes to Envy are documented in this file. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Envy follows
[Semantic Versioning](https://semver.org/).

## [0.1.0] - Unreleased

First release.

### Added

- **Quick Edit:** open a dotenv file with `envy .env`, from GNOME Files or from
  the file chooser, and edit it in a structured view with search by key.
- Editing of unquoted, single-quoted, double-quoted and multiline values;
  adding and deleting variables; pasting blocks of `KEY=value` lines with a
  preview; copying a value or the whole document; undo and redo.
- Masking of secret-looking values, with a per-row reveal.
- **Workspace:** register project folders and their service subfolders, list
  their `.env`, `.env.*` and `*.env` files and edit them in the same window.
- Environment labels (development, staging, production), correctable by hand.
- Comparison with `.env.example`, with an action to add the missing keys.
- Warnings for duplicated keys.
- **File safety:** lossless round trip, minimal edits, detection of external
  changes with a conflict view, verified saves that keep owner, group and
  permissions, and symbolic links that are never replaced by regular files.
- Command line: several files at once, single instance, a grouped error
  dialog, `--help` and `--version`.
- Flatpak packaging that reaches files only through the document portal.
- Interface in English and Spanish.
- Keyboard access to the main actions, and status changes announced to screen
  readers.

[0.1.0]: https://github.com/oscar503sv/envy/releases/tag/v0.1.0
