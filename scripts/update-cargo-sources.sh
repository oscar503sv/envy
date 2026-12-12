#!/usr/bin/env bash
# Regenerates packaging/flatpak/cargo-sources.json from Cargo.lock.
# The generator and its Python dependencies live in the user cache, never in the repository.
set -euo pipefail

readonly generator_commit="9d86d336a39b9af38b86f114b6ce5820fe260f91"
readonly generator_sha256="0a2db6be87d75910facef28ab46d4d6460802e8419ab850d0caa6a364d26b380"
readonly generator_url="https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/${generator_commit}/cargo/flatpak-cargo-generator.py"
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
readonly repo_root
readonly cache_dir="${XDG_CACHE_HOME:-$HOME/.cache}/envy-cargo-sources"
readonly venv_dir="${cache_dir}/venv"
readonly generator="${cache_dir}/flatpak-cargo-generator.py"

mkdir -p -- "$cache_dir"

# The marker is written last so a failed install is retried instead of leaving a broken venv.
if [[ ! -f "${venv_dir}/.envy-ready" ]]; then
  rm -rf -- "$venv_dir"
  python3 -m venv "$venv_dir"
  "${venv_dir}/bin/pip" install --quiet \
    'aiohttp<4.0.0,>=3.9.5' \
    'PyYAML<7.0.0,>=6.0.2' \
    'tomlkit>=0.13.3,<1.0'
  touch -- "${venv_dir}/.envy-ready"
fi

curl -fsSL --proto '=https' --tlsv1.2 --retry 3 "$generator_url" -o "$generator"
echo "${generator_sha256}  ${generator}" | sha256sum --check --strict --quiet

cd -- "$repo_root"
"${venv_dir}/bin/python" -I "$generator" Cargo.lock -o packaging/flatpak/cargo-sources.json
python3 -I scripts/check-cargo-sources.py
