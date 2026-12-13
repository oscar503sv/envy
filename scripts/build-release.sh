#!/usr/bin/env bash
# Builds release artifacts from a clean clone of a commit, never from the working tree,
# so local edits and untracked files cannot leak into what gets published.
#
# Usage: scripts/build-release.sh [REF]   (default: HEAD)
#
# Output in ${XDG_CACHE_HOME:-~/.cache}/envy-release/<version>-<short sha>/:
#   envy-<version>.tar.gz      source archive (git archive)
#   envy-<version>.flatpak     Flatpak bundle for x86_64
#   SHA256SUMS
set -euo pipefail

readonly app_id="io.github.oscar503sv.Envy"
readonly manifest="packaging/flatpak/${app_id}.json"
readonly runtime_repo="https://dl.flathub.org/repo/flathub.flatpakrepo"
for tool in git cargo flatpak sha256sum; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "error: ${tool} is required" >&2
    exit 1
  fi
done

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
readonly repo_root
readonly ref="${1:-HEAD}"

commit="$(git -C "$repo_root" rev-parse --verify --end-of-options "${ref}^{commit}")"
readonly commit
version="$(git -C "$repo_root" show "${commit}:Cargo.toml" | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1)"
readonly version
# The version becomes part of a directory that is deleted below, so it must be a plain SemVer.
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
  echo "error: cannot read a valid version from Cargo.toml at ${commit}" >&2
  exit 1
fi

readonly work_dir="${XDG_CACHE_HOME:-$HOME/.cache}/envy-release/${version}-${commit:0:12}"
if [[ "$work_dir" != /* ]]; then
  echo "error: the cache directory must be an absolute path" >&2
  exit 1
fi
readonly src="${work_dir}/src"
readonly out="${work_dir}/artifacts"
rm -rf -- "$work_dir"
mkdir -p -- "$out"

git clone --quiet --no-local --no-checkout -- "$repo_root" "$src"
git -C "$src" checkout --quiet --detach "$commit"
echo "Building Envy ${version} from ${commit}"

git -C "$src" archive --format=tar.gz --prefix="envy-${version}/" \
  -o "${out}/envy-${version}.tar.gz" "$commit"

# The native release build only proves the clean checkout compiles; it is not published.
(cd -- "$src" && CARGO_TARGET_DIR="${work_dir}/target" cargo build --release --locked)

if command -v flatpak-builder >/dev/null 2>&1; then
  builder=(flatpak-builder)
else
  builder=(flatpak run org.flatpak.Builder --user)
fi
(cd -- "$src" && "${builder[@]}" --force-clean \
  --state-dir="${work_dir}/flatpak-state" \
  --repo="${work_dir}/flatpak-repo" \
  "${work_dir}/flatpak-build" "$manifest")
flatpak build-bundle --runtime-repo="$runtime_repo" \
  "${work_dir}/flatpak-repo" "${out}/envy-${version}.flatpak" "$app_id"

(cd -- "$out" && sha256sum -- "envy-${version}.tar.gz" "envy-${version}.flatpak" > SHA256SUMS)
echo "Artifacts for ${commit}:"
cat -- "${out}/SHA256SUMS"
echo "in ${out}"
