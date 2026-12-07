#!/usr/bin/env python3
"""Generate deterministic synthetic .env files for ENV-T074.

Every value is fake: it contains ENVY_TEST_SENTINEL_9F2C plus a counter. The
output only depends on the requested size, the seed and the generator version,
so repeated runs are byte-identical. The script never prints the destination
path, keys or values.
"""

from __future__ import annotations

import argparse
import os
import random
import sys

SENTINEL = "ENVY_TEST_SENTINEL_9F2C"
DEFAULT_SEED = 74074
DEFAULT_BYTES = 8 * 1024 * 1024 - 4096


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Generate a deterministic synthetic .env file.",
    )
    parser.add_argument("output", help="destination path")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--lines",
        type=int,
        metavar="N",
        help="exact number of physical lines",
    )
    mode.add_argument(
        "--bytes",
        type=int,
        metavar="N",
        help="exact file size in bytes (default when neither option is given: 8 MiB - 4 KiB)",
    )
    parser.add_argument(
        "--seed",
        type=int,
        default=DEFAULT_SEED,
        help=f"deterministic generator seed (default: {DEFAULT_SEED})",
    )
    parser.add_argument(
        "--force",
        action="store_true",
        help="overwrite the destination if it already exists",
    )
    return parser.parse_args(argv)


def comment(rng: random.Random, index: int) -> list[str]:
    return [f"# {SENTINEL} comment {index} ({rng.randrange(10_000):04d})"]


def blank(_rng: random.Random, _index: int) -> list[str]:
    return [""]


def raw_line(rng: random.Random, index: int) -> list[str]:
    return [f"THIS IS NOT AN ASSIGNMENT {index} {rng.randrange(1000):03d}"]


def unquoted(_rng: random.Random, index: int) -> list[str]:
    return [f"APP_KEY_VALUE_PLAIN_{index:06d}={SENTINEL}_{index}"]


def exported(_rng: random.Random, index: int) -> list[str]:
    return [f'export APP_KEY_VALUE_EXPORT_{index:06d}="{SENTINEL}_{index}"']


def single_quoted(_rng: random.Random, index: int) -> list[str]:
    return [f"APP_KEY_VALUE_SINGLE_{index:06d}='{SENTINEL}_{index}'"]


def double_quoted(_rng: random.Random, index: int) -> list[str]:
    # A literal backslash-n pair, not a line break: the value stays quoted.
    return [f'APP_KEY_VALUE_DOUBLE_{index:06d}="{SENTINEL}_{index}\\n"']


def multiline_double(_rng: random.Random, index: int) -> list[str]:
    return [
        f'APP_KEY_VALUE_MULTI_{index:06d}="{SENTINEL}_{index}',
        f"second fake line {index}",
        'third fake line"',
    ]


def multiline_single(_rng: random.Random, index: int) -> list[str]:
    return [
        f"APP_KEY_VALUE_MLSINGLE_{index:06d}='{SENTINEL}_{index}",
        f"still fake {index}'",
    ]


def duplicate(_rng: random.Random, index: int) -> list[str]:
    return [f"APP_KEY_VALUE_DUPLICATE={SENTINEL}_DUP_{index}"]


SHAPES = [
    comment,
    blank,
    unquoted,
    exported,
    single_quoted,
    double_quoted,
    multiline_double,
    multiline_single,
    duplicate,
    raw_line,
]


def pick_node(rng: random.Random, index: int) -> list[str]:
    # Duplicate keys and comments are deliberately frequent so the corpus
    # exercises every row kind instead of a uniform list of assignments.
    if index % 29 == 0:
        return duplicate(rng, index)
    if index % 7 == 0:
        return comment(rng, index)
    if index % 11 == 0:
        return blank(rng, index)
    return rng.choice(SHAPES)(rng, index)


def render(lines: list[str]) -> bytes:
    return ("\n".join(lines) + "\n").encode("utf-8")


def generate_lines(rng: random.Random, count: int) -> bytes:
    if count <= 0:
        raise ValueError("--lines must be positive")
    lines: list[str] = []
    index = 0
    while len(lines) < count:
        node = pick_node(rng, index)
        remaining = count - len(lines)
        if len(node) > remaining:
            # Fill the tail with single-line nodes so the exact count holds.
            node = comment(rng, index) if remaining == 1 else blank(rng, index)
            node = node[:remaining]
        lines.extend(node)
        index += 1
    return render(lines)


def generate_bytes(rng: random.Random, target: int) -> bytes:
    if target < 2:
        raise ValueError("--bytes must be at least 2")
    body = bytearray()
    index = 0
    while True:
        node = render(pick_node(rng, index))
        if len(body) + len(node) > target:
            break
        body.extend(node)
        index += 1
    remaining = target - len(body)
    if remaining == 1:
        body.extend(b"\n")
    elif remaining >= 2:
        # A final comment pads the file to the exact requested size.
        body.extend(b"#" + b"x" * (remaining - 2) + b"\n")
    return bytes(body)


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    count_lines = args.lines
    if count_lines is None:
        target_bytes = args.bytes if args.bytes is not None else DEFAULT_BYTES
    else:
        target_bytes = 0

    rng = random.Random(args.seed)
    try:
        if count_lines is not None:
            data = generate_lines(rng, count_lines)
        else:
            data = generate_bytes(rng, target_bytes)
    except ValueError as error:
        sys.stderr.write(f"error: {error}\n")
        return 2

    flags = os.O_WRONLY | os.O_CREAT | (os.O_TRUNC if args.force else os.O_EXCL)
    try:
        descriptor = os.open(args.output, flags, 0o600)
    except FileExistsError:
        sys.stderr.write("error: destination exists; pass --force to overwrite\n")
        return 2
    except OSError as error:
        sys.stderr.write(f"error: cannot create destination ({error.strerror})\n")
        return 2
    try:
        with os.fdopen(descriptor, "wb") as handle:
            handle.write(data)
    except OSError as error:
        sys.stderr.write(f"error: cannot write destination ({error.strerror})\n")
        return 2

    physical_lines = data.count(b"\n")
    sys.stdout.write(
        f"wrote {len(data)} bytes, {physical_lines} physical lines, seed {args.seed}\n"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
