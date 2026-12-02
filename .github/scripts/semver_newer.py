#!/usr/bin/env python3
"""Exit 0 when the first version is newer than the second, by semver rules.

Used to keep the beta update feed from going backwards: a stable hotfix
published after a newer beta must not replace that beta in the feed.

    semver_newer.py 1.2.0-beta.1 1.1.1   -> exit 0 (newer)
    semver_newer.py 1.1.0 1.1.0-beta.3   -> exit 0 (a release beats its betas)
    semver_newer.py 1.1.0-beta.2 1.1.0   -> exit 1
"""

import sys


def key(version: str):
    core, _, pre = version.strip().lstrip("v").partition("-")
    numbers = tuple(int(part) for part in core.split("."))
    if not pre:
        # A release sorts after every prerelease of the same version.
        return numbers, (1,)
    parts = tuple(
        (0, int(p), "") if p.isdigit() else (1, 0, p) for p in pre.split(".")
    )
    return numbers, (0, parts)


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: semver_newer.py A B", file=sys.stderr)
        return 2
    return 0 if key(sys.argv[1]) > key(sys.argv[2]) else 1


if __name__ == "__main__":
    sys.exit(main())
