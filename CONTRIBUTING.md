# Contributing to Envy

**English** · [Español](CONTRIBUTING.es.md)

Thanks for your interest in Envy! Bug reports, translations, documentation fixes and patches are all welcome.

The product requirements ([`docs/PRD.md`](docs/PRD.md)), the technical design ([`docs/TECHNICAL_DESIGN.md`](docs/TECHNICAL_DESIGN.md)) and the supported syntax ([`docs/SYNTAX.md`](docs/SYNTAX.md)) are written in Spanish. Comments in the code cite design decisions as `D-xx` and planning tasks as `ENV-T###`; the decision log and the v0.1.0 plan are kept in the [`archive/v0.1.0-process`](https://github.com/oscar503sv/envy/tree/archive/v0.1.0-process/docs/planning) branch.

## Ground rules

- **Never share real secrets.** Do not paste real `.env` contents, tokens, passwords or private keys in issues, pull requests, logs, screenshots or test fixtures. Use obviously fake values such as `EXAMPLE_TOKEN_123`.
- Be respectful. Everyone taking part in Envy follows the [Code of Conduct](CODE_OF_CONDUCT.md).
- Keep the scope in mind. Envy is a local editor for dotenv files. Features such as cloud sync, remote secret providers, running commands or variable expansion are explicit non-goals (see PRD §2.2).

## Reporting bugs

Open an issue with:

- What you did, what you expected and what happened instead.
- Your distribution, GNOME version and how you installed Envy (Flatpak or native).
- A **synthetic** minimal `.env` that reproduces the problem, if the bug involves parsing or saving. Describe line endings, BOM, quotes and permissions when they matter.

If Envy lost or corrupted data, say so in the title. These bugs have the highest priority.

## Reporting security issues

Do **not** open a public issue for vulnerabilities, for example secret leaks in logs, unsafe file handling or symlink attacks. Report them privately as described in the [security policy](SECURITY.md).

## Proposing changes

1. For anything beyond a small fix, open an issue first so the approach can be agreed before you write code.
2. Fork the repository and create a branch from `main` (for example `feat/paste-preview` or `fix/crlf-insert`).
3. Keep each pull request focused on one change and reference the issue it addresses.
4. Make sure every check below passes before requesting a review, and fill in the pull request template.
5. Every change reaches `main` through a pull request. The three CI checks, `Formatting, Clippy and tests`, `Supply-chain checks` and `Linux packages`, and the automated CodeRabbit review must pass before it can be merged.

## Building and testing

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

To measure performance, generate synthetic files with fake values and time them in release mode:

```sh
mkdir -p "$HOME/.cache/envy-perf"
python3 scripts/gen-synthetic-env.py "$HOME/.cache/envy-perf/20k.env" --lines 20000
cargo run --release --locked --example perf_baseline -- "$HOME/.cache/envy-perf/20k.env"
GDK_BACKEND=x11 cargo run --release --locked --example perf_ui -- "$HOME/.cache/envy-perf/20k.env"
```

### Flatpak

The manifest is in [`packaging/flatpak/`](packaging/flatpak/). With `flatpak-builder` and the GNOME 51 SDK and the `rust-stable` SDK extension installed:

```sh
flatpak-builder --user --install --force-clean \
  --state-dir="$HOME/.cache/envy-flatpak/state" \
  "$HOME/.cache/envy-flatpak/build" \
  packaging/flatpak/io.github.oscar503sv.Envy.json
flatpak run io.github.oscar503sv.Envy
```

Inside the sandbox Envy only sees the files you give it through the document portal. The README explains how to open files from a terminal.

The build is offline: after changing `Cargo.lock`, regenerate `packaging/flatpak/cargo-sources.json` with `scripts/update-cargo-sources.sh`. The permissions and their reasons are explained in [`packaging/flatpak/README.md`](packaging/flatpak/README.md).

### Translations

Source strings are in English. The catalogs are in [`po/`](po/), and [`po/README.md`](po/README.md) explains how to update the template and add or review a translation.

### Releases

Before tagging, the version in `Cargo.toml`, the first `<release>` of the metainfo and the first entry of `CHANGELOG.md` must match; `tests/app_metadata.rs` checks it. Also update the version in every file name of the install instructions of `README.md` and `README.es.md`, both in the text and in the commands. Then push a `vX.Y.Z` tag on a commit of `main`. The [Release workflow](.github/workflows/release.yml) checks the tag, builds every asset, publishes the GitHub release with the changelog section as its notes and updates the AUR:

| Asset | Contents |
| ----- | -------- |
| `envy-X.Y.Z.tar.gz` | Source archive |
| `envy-X.Y.Z.flatpak` | Flatpak bundle |
| `envy-editor_X.Y.Z_amd64.deb` | Debian and Ubuntu package (Ubuntu 24.04, Debian 13 or newer) |
| `envy-editor-X.Y.Z-1.x86_64.rpm` | Fedora package |
| `envy-editor-X.Y.Z-x86_64.tar.gz` | Prebuilt binary, used by the `envy-editor-bin` AUR package |
| `SHA256SUMS` | Checksums of all of the above |

The binary is built on Ubuntu 24.04, the oldest supported base, so it also runs on newer distributions. The Linux packages job of CI installs the .deb, the .rpm and both AUR packages in clean containers on every pull request; run the same check locally with `scripts/install-nfpm.sh ~/.local/bin` (once, to get the same checksum-verified nfpm as CI; make sure `~/.local/bin` is in your `PATH`), `scripts/build-packages.sh dist`, `git archive --format=tar.gz --prefix=envy-X.Y.Z/ -o dist/envy-X.Y.Z.tar.gz HEAD` and `CONTAINER_ENGINE=podman scripts/test-packages.sh dist`.

The AUR packages `envy-editor` (built from source) and `envy-editor-bin` are pushed with the SSH key in the `AUR_SSH_PRIVATE_KEY` repository secret; without it the workflow skips that step. Running the workflow by hand with the tag of an existing release adds the assets it is missing and rebuilds `SHA256SUMS` from every published asset, without replacing any other asset; it updates the AUR only if you tick *Also update the AUR packages*, and never overwrites a newer version or a `pkgrel` bumped by hand.

`scripts/build-release.sh <commit>` still builds the source archive and the Flatpak bundle locally from a clean clone, to check a release before tagging it.

## Development guidelines

### Code

- Code, identifiers and comments are written in English.
- Format with `cargo fmt` and keep `cargo clippy --all-targets -- -D warnings` clean.
- Write comments only to explain *why*, not *what*.
- Follow the architecture in [`docs/TECHNICAL_DESIGN.md`](docs/TECHNICAL_DESIGN.md). The domain core (parser, document model, edit commands) must not depend on GTK.
- Do not add a dependency without discussing it first. Check whether something equivalent already exists in the project or in the standard library.

### File safety and privacy

These rules are non-negotiable, and reviews check them explicitly:

- Unmodified bytes must survive a round trip exactly. Never normalize line endings, trim whitespace or rebuild the file from a map of keys.
- Never write variable values to logs, error messages, `Debug` output, panics or configuration files.
- Never execute or expand file contents.
- Never report a save as successful unless it has been verified, and never overwrite an externally modified file silently.

### Tests

- Every bug fix comes with a test that reproduces it.
- Parser and editing changes need fixture-based tests, including CRLF, mixed line endings, BOM, missing trailing newline, multiline values and unsupported syntax. Property-based tests are welcome.
- File-system behavior is tested against real temporary files, not mocks.
- Run the whole suite with `cargo test` before opening a pull request. GTK tests that need a display are marked `#[ignore]`, so a run without a display reports them as ignored, never as passed; run them with `cargo test --locked --bin envy -- --ignored` in a desktop session or under `xvfb-run`.

### Commits

Use [Conventional Commits](https://www.conventionalcommits.org/):

```
feat(parser): support export prefix
fix(storage): keep file mode after save
docs: describe CLI usage under Flatpak
```

Common types are `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci` and `chore`. Write the subject in the imperative mood and in English.

### User interface

- Follow the [GNOME Human Interface Guidelines](https://developer.gnome.org/hig/) and use libadwaita widgets.
- Every action must be usable with the keyboard alone, with visible focus.
- Never convey information through color alone, and give icon-only buttons accessible names.
- Mark user-visible strings for translation.

## License

By contributing, you agree that your contributions are licensed under the [GNU General Public License v3.0 or later](LICENSE), the same license as the project.
