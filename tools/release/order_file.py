#!/usr/bin/env python3
import argparse
import re
import subprocess
from pathlib import Path

FUNCTION = re.compile(r"^  (\S.*):$")
BLOCKS = re.compile(r"^\s+Block counts: \[([0-9, ]*)\]")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--profile", required=True)
    parser.add_argument("--llvm-profdata", required=True)
    parser.add_argument("--output", required=True)
    args = parser.parse_args()
    showed = subprocess.run([args.llvm_profdata, "show", "--all-functions", "--counts", args.profile], capture_output=True, text=True, check=True)
    entries = []
    current = None
    counts = None
    for line in showed.stdout.splitlines():
        function = FUNCTION.match(line)
        if function:
            if current is not None:
                entries.append((max(counts) if counts else 0, current))
            current = function.group(1)
            counts = None
            continue
        blocks = BLOCKS.match(line)
        if blocks and current is not None:
            numbers = [int(item) for item in blocks.group(1).split(",") if item.strip()]
            counts = numbers
    if current is not None:
        entries.append((max(counts) if counts else 0, current))
    seen = set()
    ordered = []
    entries.sort(key=lambda item: (-item[0], item[1]))
    for _, name in entries:
        symbol = name.rsplit(";", 1)[-1]
        if symbol not in seen:
            seen.add(symbol)
            ordered.append(symbol)
    Path(args.output).write_text("\n".join(ordered) + "\n")
    print(f"order_file: wrote {len(ordered)} symbols from {len(entries)} profile entries")


if __name__ == "__main__":
    main()
