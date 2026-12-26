#!/usr/bin/env python3
"""Fails when the published RV Timeline would leave out the runs of the version this repository is about to release.

RV Timeline reads a run only when it knows the tool's major.minor version. A release that it does not know yet would
drop that tool's results from every timeline, so RV Timeline is released first. Shared file, the same in every tool.

Usage: python scripts/check_timeline_version.py <tool> <version> <src/core/src/readers/mod.rs of RV Timeline>
Exit code 0: known, or RV Timeline does not read this tool at all. 1: not known. 2: the table could not be read.
"""

import re
import sys


def known_versions(source: str) -> dict[str, set[tuple[int, int]]]:
    """The table `const TABLE` of RV Timeline: tool -> (major, minor) versions it reads."""
    table = re.search(r"^const TABLE\b.*?^\];", source, re.S | re.M)
    if not table:
        return {}
    rows = re.findall(r'"(rv-[a-z]+)",\s*&\[(.*?)\]', table.group(0), re.S)
    size = re.search(r";\s*(\d+)\]\s*=", table.group(0))
    if not size or int(size[1]) != len(rows):
        return {}  # a row in a form this script does not read must not look like a tool that is not in the table
    return {t: {(int(a), int(b)) for a, b in re.findall(r"\((\d+), (\d+)\)", v)} for t, v in rows}


def main(args: list[str]) -> int:
    if len(args) != 3:
        print(__doc__)
        return 2
    tool, version, path = args
    with open(path, encoding="utf-8") as f:
        table = known_versions(f.read())
    if "rv-hashinv" not in table or not all(table.values()):
        print(f"error: {path} holds no version table that this script reads")
        return 2
    m = re.fullmatch(r"(\d+)\.(\d+)\.\d+(?:[-+].*)?", version.strip())
    if not m:
        print(f"error: {version!r} is not a version")
        return 2
    if tool not in table:
        print(f"ok: RV Timeline does not read runs of {tool}")
        return 0
    if (int(m[1]), int(m[2])) in table[tool]:
        print(f"ok: the published RV Timeline reads {tool} {m[1]}.{m[2]}")
        return 0
    known = ", ".join(f"{a}.{b}" for a, b in sorted(table[tool]))
    print(f"error: the published RV Timeline reads {tool} {known}, not {version}: release RV Timeline with it first")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
