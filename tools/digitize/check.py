"""Rerun the recipes and compare their CSVs with the ones in `data/`.

    uv run python check.py                    # every recipe
    uv run python check.py kodak_portra_400   # some of them

The data is the product: a change to the library or to a recipe's
layout must leave every CSV byte for byte as it is. Recipes run with
`OE_DATA` pointing into the scratch directory, so `data/` itself is
never written. Exit status 1 if anything differs.

"Every recipe" is `stocks/*.py` plus `tools/reference/kodak_wratten.py`,
the one reference generator built on this library.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from digitize import REPO, SCRATCH

HERE = Path(__file__).resolve().parent
WORK = SCRATCH / "check"

WRATTEN = "kodak_wratten"
WRATTEN_SCRIPT = REPO / "tools" / "reference" / "kodak_wratten.py"

# CSVs in `data/` that a full run has to rewrite
OWNED = ("stocks/*/*.csv", "reference/filter_wratten_*.csv")


def main() -> None:
    """Rerun, compare, print the verdict."""
    names = sys.argv[1:] or [*recipes(), WRATTEN]
    full = not sys.argv[1:]

    shutil.rmtree(WORK, ignore_errors=True)
    (WORK / "logs").mkdir(parents=True)

    with ThreadPoolExecutor(max_workers=os.cpu_count()) as pool:
        failed = [n for n, ok in zip(names, pool.map(run, names)) if not ok]

    identical, changed, new = compare()
    missing = unwritten() if full else []

    print(f"{len(names)} recipes rerun, "
          f"{len(identical) + len(changed) + len(new)} CSVs written")
    print(f"  {len(identical):4d} identical to data/")
    listing("changed", changed)
    listing("new (not in data/)", new)
    if full:
        listing("in data/ but not rewritten", missing)
    listing(f"recipes failed (see {WORK / 'logs'})", failed)

    if changed or new or missing or failed:
        sys.exit(1)


def recipes() -> list[str]:
    """Id of every stock recipe."""
    return sorted(p.stem for p in (HERE / "stocks").glob("[a-z]*.py"))


def run(name: str) -> bool:
    """Run one recipe into the scratch data root, keep its output."""
    if name == WRATTEN:
        command = [sys.executable, str(WRATTEN_SCRIPT)]
    else:
        command = [sys.executable, "-m", f"stocks.{name}"]

    result = subprocess.run(
        command, cwd=HERE, capture_output=True, text=True,
        env={**os.environ, "OE_DATA": str(WORK / "data")},
    )
    log = WORK / "logs" / f"{name}.log"
    log.write_text(result.stdout + result.stderr)

    return result.returncode == 0


def compare() -> tuple[list[str], list[str], list[str]]:
    """Sort the rewritten CSVs into identical, changed and new."""
    identical, changed, new = [], [], []

    for path in sorted((WORK / "data").rglob("*.csv")):
        name = str(path.relative_to(WORK / "data"))
        committed = REPO / "data" / name

        if not committed.exists():
            new.append(name)
        elif committed.read_bytes() == path.read_bytes():
            identical.append(name)
        else:
            changed.append(name)

    return identical, changed, new


def unwritten() -> list[str]:
    """CSVs of `data/` that no recipe wrote: orphans, or a lost figure."""
    data = REPO / "data"
    return sorted(
        str(path.relative_to(data))
        for pattern in OWNED
        for path in data.glob(pattern)
        if not (WORK / "data" / path.relative_to(data)).exists()
    )


def listing(title: str, names: list[str]) -> None:
    """Print a count and, under it, what was counted."""
    print(f"  {len(names):4d} {title}")
    for name in names:
        print(f"         {name}")


if __name__ == "__main__":
    main()
