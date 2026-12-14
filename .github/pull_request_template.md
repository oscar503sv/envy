<!-- Never paste real secrets: use synthetic values such as EXAMPLE_TOKEN_123. -->

## Summary

<!-- What does this change and why? -->

Closes #

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Translation
- [ ] Documentation
- [ ] Refactoring or maintenance

## How it was tested

<!-- Commands you ran and manual steps you followed. Mention your distribution and whether you tested native, Flatpak or both. -->

## Checklist

- [ ] `cargo fmt --check` and `cargo clippy --all-targets --all-features --locked -- -D warnings` pass.
- [ ] `cargo test --locked --all-targets` passes, and I added tests for the change.
- [ ] Unedited bytes still survive a save unchanged (no line ending, whitespace or quote normalisation).
- [ ] No keys, values, contents or paths appear in logs, errors or test output.
- [ ] New user-visible strings are marked for translation.
- [ ] If `Cargo.lock` changed, I regenerated `packaging/flatpak/cargo-sources.json`.
- [ ] The changelog is updated when users will notice the change.

<!-- For interface changes, add before and after screenshots. -->
