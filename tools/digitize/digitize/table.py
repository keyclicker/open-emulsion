"""Tables: curves on a shared grid, and the CSV they are written as."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np


@dataclass
class Table:
    """Curves sampled on a shared abscissa. NaN = not plotted."""

    x: np.ndarray
    columns: dict[str, np.ndarray]

    def merged(self, other: Table) -> Table:
        """Join two tables with the same grid step on the union grid."""
        keys = sorted({round(float(v), 6) for v in (*self.x, *other.x)})
        index = {k: i for i, k in enumerate(keys)}

        columns = {}
        for table in (self, other):
            for name, values in table.columns.items():
                column = np.full(len(keys), np.nan)
                for v, value in zip(table.x, values):
                    column[index[round(float(v), 6)]] = value
                columns[name] = column

        return Table(np.array(keys), columns)

    def scaled(self, factor: float) -> Table:
        """The table with every column multiplied by `factor`."""
        columns = {n: v * factor for n, v in self.columns.items()}
        return Table(self.x, columns)


def write_csv(path: Path, abscissa: str, table: Table) -> Path:
    """Write a table in the `data/README.md` CSV convention.

    Columns come out in the table's own order. `wavelength_nm` is
    written as integers, any other abscissa with up to 4 decimals.
    """
    names = list(table.columns)
    integer = abscissa == "wavelength_nm"

    rows = [",".join([abscissa, *names])]
    for i, x in enumerate(table.x):
        head = _integer(x) if integer else _decimal(x)
        cells = [
            "" if np.isnan(table.columns[n][i])
            else f"{table.columns[n][i]:.4f}"
            for n in names
        ]
        rows.append(",".join([head, *cells]))

    path.write_text("\n".join(rows) + "\n")
    return path


def _integer(x: float) -> str:
    """An abscissa on an integer grid."""
    return f"{int(round(x))}"


def _decimal(x: float) -> str:
    """An abscissa with 4 decimals, trailing zeros dropped."""
    text = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if text == "-0" else text
