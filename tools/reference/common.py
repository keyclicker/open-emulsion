"""Shared plumbing of the `data/reference` generators.

Every generator downloads its sources into the scratch cache, converts
them to the CSV convention of `data/README.md` and prints the sha256
of each source file, which `data/reference/index.toml` records.

Number formats, by kind of source:

- decimal text (CSV, a printed table): digits are kept verbatim,
  `plain` only rewrites the notation;
- floats that are literals of published decimals (a Python table):
  `exact` gives back the shortest decimal that is the same float;
- measured binary floats (JSON): `short` keeps six significant digits;
- digitized curves: four decimals, written by `tools/digitize`.
"""

from __future__ import annotations

import hashlib
import os
import urllib.request
from decimal import Decimal
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
OUT = REPO / "data" / "reference"

# Downloads, git-ignored: `.sources/reference`. `OE_SOURCES` moves
# the root, as for `tools/digitize`
SOURCES = (
    Path(os.environ.get("OE_SOURCES", REPO / ".sources")).expanduser()
    / "reference"
)

# kodak.com and cie.co.at refuse urllib's default agent
USER_AGENT = "Mozilla/5.0 (X11; Linux x86_64) open-emulsion-tools"


def sha256(path: Path) -> str:
    """Hex digest of a file, for `sha256` in `index.toml`."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def fetch(family: str, url: str, name: str | None = None) -> Path:
    """Download `url` into `SOURCES/<family>/` unless it is cached.

    Prints the file's sha256 either way.
    """
    path = SOURCES / family / (name or url.rsplit("/", 1)[-1])
    path.parent.mkdir(parents=True, exist_ok=True)

    if not path.exists():
        headers = {"User-Agent": USER_AGENT}
        request = urllib.request.Request(url, headers=headers)
        with urllib.request.urlopen(request, timeout=60) as response:
            path.write_bytes(response.read())

    print(f"source {sha256(path)}  {url}")
    return path


def plain(text: str) -> str:
    """A published decimal in plain notation, digits untouched.

    `3.769647E-03` → `0.003769647`; `NaN` and blanks → empty cell.
    """
    text = text.strip()
    if text == "" or text.lower() == "nan":
        return ""

    return format(Decimal(text), "f")


def exact(value: float) -> str:
    """A float literal as the decimal it was written as: 28.0 → `28`."""
    text = plain(repr(float(value)))
    return text[:-2] if text.endswith(".0") else text


def short(value: float, digits: int = 6) -> str:
    """A measured float as a decimal with `digits` significant digits."""
    if value != value:  # NaN
        return ""

    return format(Decimal(f"{value:.{digits - 1}e}"), "f")


def write_csv(name: str, columns: str, rows: list[list[str]]) -> Path:
    """Write `data/reference/<name>`.

    `rows` hold formatted cells, wavelength first. The wavelength grid
    must be uniform and integer: that is the contract of the loader.
    """
    width = len(columns.split(","))
    grid = [int(row[0]) for row in rows]
    steps = {b - a for a, b in zip(grid, grid[1:])}

    if len(steps) != 1 or min(steps) <= 0:
        raise ValueError(f"{name}: wavelength grid is not uniform: {steps}")
    if any(len(row) != width for row in rows):
        raise ValueError(f"{name}: a row does not have {width} cells")

    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / name
    path.write_text("\n".join([columns, *(",".join(r) for r in rows)]) + "\n")

    print(f"wrote  {name}: {grid[0]}-{grid[-1]} nm, step {steps.pop()}")
    return path
