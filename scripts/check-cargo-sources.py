#!/usr/bin/env python3
"""Fails unless packaging/flatpak/cargo-sources.json vendors exactly the crates.io packages in Cargo.lock.

Running this in CI means a tampered or stale regeneration is caught without trusting the generator.
"""
import json
import re
import sys
import tomllib
from pathlib import Path

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
ARCHIVE_URL = re.compile(r"https://static\.crates\.io/crates/([^/]+)/\1-([^/]+)\.crate")
EXPECTED_CONFIG = (
    '[source.vendored-sources]\ndirectory = "cargo/vendor"\n\n'
    '[source.crates-io]\nreplace-with = "vendored-sources"\n'
)


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    lock = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))
    sources = json.loads((root / "packaging/flatpak/cargo-sources.json").read_text(encoding="utf-8"))
    problems: list[str] = []

    locked: dict[tuple[str, str], str] = {}
    for package in lock.get("package", []):
        source = package.get("source")
        if source is None:
            continue
        if source != CRATES_IO:
            problems.append(f"non crates.io source in Cargo.lock: {package['name']}")
            continue
        locked[(package["name"], package["version"])] = package["checksum"]

    archives: dict[tuple[str, str], str] = {}
    checksums: dict[str, str] = {}
    has_config = False
    for entry in sources:
        kind = entry.get("type")
        if kind == "archive":
            match = ARCHIVE_URL.fullmatch(entry.get("url", ""))
            if match is None:
                problems.append(f"unexpected archive url: {entry.get('url')}")
                continue
            key = (match[1], match[2])
            if entry.get("dest") != f"cargo/vendor/{key[0]}-{key[1]}":
                problems.append(f"unexpected dest for {key[0]}")
            archives[key] = entry.get("sha256", "")
        elif kind == "inline" and entry.get("dest-filename") == ".cargo-checksum.json":
            checksums[entry.get("dest", "")] = json.loads(entry.get("contents", "{}")).get("package", "")
        elif kind == "inline" and entry.get("dest") == "cargo" and entry.get("dest-filename") == "config":
            has_config = entry.get("contents") == EXPECTED_CONFIG
        else:
            problems.append(f"unexpected source entry of type {kind}")

    if not has_config:
        problems.append("missing or unexpected cargo config entry")
    for key in sorted(locked.keys() - archives.keys()):
        problems.append(f"missing from cargo-sources.json: {key[0]} {key[1]}")
    for key in sorted(archives.keys() - locked.keys()):
        problems.append(f"not in Cargo.lock: {key[0]} {key[1]}")
    for key in sorted(locked.keys() & archives.keys()):
        if locked[key] != archives[key]:
            problems.append(f"sha256 mismatch: {key[0]} {key[1]}")
        if checksums.get(f"cargo/vendor/{key[0]}-{key[1]}") != locked[key]:
            problems.append(f"checksum file mismatch: {key[0]} {key[1]}")

    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        return 1
    print(f"cargo-sources.json matches Cargo.lock ({len(locked)} crates)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
