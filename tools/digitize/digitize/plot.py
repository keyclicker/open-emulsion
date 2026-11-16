"""A calibrated plot: two axes, curves as polylines, one uniform grid.

`Figure` (vector) and `RasterFigure` (pixels) differ in how they find
a curve. From there on a curve is a list of `(n, 2)` polylines in
plot coordinates and both share this module: resampling onto the
grids of `data/README.md` and the QA report.
"""

from __future__ import annotations

import math

import numpy as np

from .axes import Axis
from .table import Table

# --------------------------------------------------------------------
# QA convention, shared by vector and raster overlays
# --------------------------------------------------------------------

# Column name → colour of its overlay dots
PALETTE = {
    "r": (0.90, 0.10, 0.10),
    "g": (0.00, 0.62, 0.20),
    "b": (0.10, 0.30, 0.95),
    "cyan": (0.00, 0.65, 0.80),
    "magenta": (0.85, 0.00, 0.75),
    "yellow": (0.85, 0.65, 0.00),
    "dmin": (0.55, 0.35, 0.10),
    "midscale": (0.45, 0.45, 0.45),
    "all": (0.90, 0.10, 0.10),
}

# Dots of a column the palette does not name
OTHER = (1.0, 0.4, 0.0)

# Every dot gets a black rim: it shows on a curve of the dot's own
# colour, the coloured core shows on a black one
RIM = (0.0, 0.0, 0.0)

# Every `EVERY`-th sample is drawn, so the curve shows between dots
EVERY = 2

# --------------------------------------------------------------------
# Resampling
# --------------------------------------------------------------------

# A grid line this far past a curve's end, in grid steps, still reads
# the end vertex: float noise must not drop the first or last row
GRID_SLACK = 1e-9

# A curve end this close to a frame edge, in plot units, was drawn up
# to the frame: half the 1 pt stroke of a frame line
FRAME_REACH = 0.5

Curve = list[np.ndarray]


class Plot:
    """Two calibrated axes over plot coordinates."""

    def __init__(self, x: Axis, y: Axis):
        """Axes map plot coordinates (points or pixels) to values."""
        self.x = x
        self.y = y

    def resample(
        self,
        curves: dict[str, Curve],
        step: float | None = None,
        per_decade: int | None = None,
        spread: float = 0.01,
        frame: tuple[float, float] | None = None,
    ) -> Table:
        """Sample curves on one uniform grid of axis values.

        Cells outside a curve stay empty. Where a curve crosses a
        grid line more than once (an outline, overlapping pieces) the
        crossings are averaged.

        Args:
            curves: Column name → polylines of that curve.
            step: Linear grid on multiples of `step`.
            per_decade: Log grid on 10^(k / per_decade), instead.
            spread: Largest distance between crossings of one grid
                line, in y axis units (decades on a log axis). Raise
                it to the stroke thickness for outlined curves.
            frame: x values of the frame's left and right edge, for
                curves drawn up to the frame. Such a path stops a
                fraction of the frame's line width short of it, or
                past it, and would lose its first or last row: an end
                within `FRAME_REACH` of an edge is moved onto it and
                keeps its y. This is not extrapolation.

        Raises:
            ValueError: Crossings of one grid line differ by more
                than `spread`: two curves in one column.
        """
        if frame is not None:
            edges = self.x.to_plot(np.array(frame, dtype=float))
            curves = {name: _reaching(lines, edges)
                      for name, lines in curves.items()}

        lo = min(line[:, 0].min() for c in curves.values() for line in c)
        hi = max(line[:, 0].max() for c in curves.values() for line in c)
        v0, v1 = sorted(self.x.to_value(np.array([lo, hi])))

        if step is not None:
            k = np.arange(math.ceil(v0 / step - GRID_SLACK),
                          math.floor(v1 / step + GRID_SLACK) + 1)
            grid = k * step
            slack = GRID_SLACK * step * abs(self.x.scale)
        else:
            k = np.arange(
                math.ceil(math.log10(v0) * per_decade - GRID_SLACK),
                math.floor(math.log10(v1) * per_decade + GRID_SLACK) + 1,
            )
            grid = 10.0 ** (k / per_decade)
            slack = GRID_SLACK / per_decade * abs(self.x.scale)

        grid_plot = self.x.to_plot(grid)
        columns = {}
        for name, lines in curves.items():
            plot_y = _crossings(lines, grid_plot, slack,
                                spread * abs(self.y.scale), name)
            columns[name] = self.y.to_value(plot_y)

        keep = ~np.all([np.isnan(c) for c in columns.values()], axis=0)
        return Table(grid[keep], {n: c[keep] for n, c in columns.items()})

    def report(self, name: str, table: Table) -> None:
        """Print what an overlay cannot show: residuals and extents.

        One line per axis (worst tick off the fit, for the `notes` of
        an uneven grid in `stock.toml`) and one per column (where it
        starts and ends, its extremes).
        """
        for axis_name, axis in (("x", self.x), ("y", self.y)):
            unit = "decade" if axis.log else "unit"
            print(f"{name}.{axis_name}: worst tick "
                  f"{axis.residual:.4f} {unit} off the fit")

        for column, values in table.columns.items():
            valid = ~np.isnan(values)
            if not valid.any():
                print(f"{name}.{column}: empty")
                continue

            x, y = table.x[valid], values[valid]
            print(f"{name}.{column}: x {x[0]:g}..{x[-1]:g}, "
                  f"min {y.min():.3f}, max {y.max():.3f} "
                  f"at {x[np.argmax(y)]:g}")


# --------------------------------------------------------------------
# Polylines
# --------------------------------------------------------------------


def runs(line: np.ndarray, mask: np.ndarray) -> Curve:
    """Runs of `line` where `mask` holds (at least two points)."""
    out, start = [], None
    for i, inside in enumerate(mask):
        if inside and start is None:
            start = i
        elif not inside and start is not None:
            out.append(line[start:i])
            start = None
    if start is not None:
        out.append(line[start:])

    return [run for run in out if len(run) >= 2]


def _reaching(lines: Curve, edges: np.ndarray) -> Curve:
    """Copies of `lines` with ends near a frame edge moved onto it."""
    out = [line.copy() for line in lines]

    for line in out:
        for end in (0, -1):
            for edge in edges:
                if abs(line[end, 0] - edge) <= FRAME_REACH:
                    line[end, 0] = edge

    return out


def _crossings(lines: Curve, grid_plot: np.ndarray, slack: float,
               spread: float, name: str) -> np.ndarray:
    """Plot-space y where a curve crosses each vertical grid line."""
    out = np.full(len(grid_plot), np.nan)

    for i, gx in enumerate(grid_plot):
        hits = [y for line in lines for y in _hits(line, gx, slack)]
        if not hits:
            continue

        if np.ptp(hits) > spread:
            raise ValueError(
                f"curve {name!r} is multi-valued at plot x={gx:.1f}: "
                f"{np.round(hits, 2)}. Clip it or split the drawing."
            )
        out[i] = float(np.mean(hits))

    return out


def _hits(line: np.ndarray, gx: float, slack: float) -> list[float]:
    """Plot-space y where one polyline crosses the grid line at `gx`."""
    x, y = line[:, 0], line[:, 1]
    x0, x1, y0, y1 = x[:-1], x[1:], y[:-1], y[1:]
    lo, hi = np.minimum(x0, x1), np.maximum(x0, x1)

    # Half-open segments: a shared vertex counts once
    crossing = (lo <= gx) & (gx < hi)
    t = (gx - x0[crossing]) / (x1[crossing] - x0[crossing])
    hits = list(y0[crossing] + t * (y1[crossing] - y0[crossing]))
    if hits:
        return hits

    # The end vertices belong to the line too, give or take the slack
    return [y[end] for end in (0, -1) if abs(x[end] - gx) <= slack][:1]
