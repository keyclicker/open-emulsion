"""Where the tool reads and writes."""

from __future__ import annotations

import hashlib
import os
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]

# Source PDFs, QA overlays, check runs. `OE_SCRATCH` moves it
SCRATCH = Path(
    os.environ.get("OE_SCRATCH", "~/tmp/open-emulsion")
).expanduser()

# Root the CSVs are written under. `OE_DATA` moves it: `check.py`
# reruns the recipes into a scratch copy and compares
DATA = Path(os.environ.get("OE_DATA", REPO / "data")).expanduser()


def source(name: str) -> Path:
    """Path of a source PDF: `<scratch>/sources/<name>`."""
    return SCRATCH / "sources" / name


def stock_dir(stock_id: str) -> Path:
    """`data/stocks/<id>`, created on demand."""
    path = DATA / "stocks" / stock_id
    path.mkdir(parents=True, exist_ok=True)
    return path


def reference_dir() -> Path:
    """`data/reference`, created on demand."""
    path = DATA / "reference"
    path.mkdir(parents=True, exist_ok=True)
    return path


def qa_dir(name: str) -> Path:
    """`<scratch>/qa/<name>`, created on demand: overlay images."""
    path = SCRATCH / "qa" / name
    path.mkdir(parents=True, exist_ok=True)
    return path


def sha256(path: Path) -> str:
    """Hex digest of a file, for `[source].sha256`."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()
