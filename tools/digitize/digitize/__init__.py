"""Lift curves out of datasheet figures.

A figure is a set of drawings (vector) or pixels (raster) plus two
calibrated axes. Curves are resampled in plot space onto the uniform
grids of `data/README.md` and written as CSV. Every figure gets an
overlay image so a human (or an agent) can check the result against
the page.

Typical recipe:

    page = Page(source("e4050_portra_400.pdf"), 3)
    page.dump()                      # find drawings and labels

    fig = Figure(
        page,
        x=Axis.fit([(81.2, -4.0), (118.0, -3.0), (265.6, 1.0)]),
        y=Axis.fit([(287.4, 0.0), (149.0, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(38), "g": fig.curve(37), "b": fig.curve(36)},
        step=0.02,
    )
    write_csv(stock_dir(ID) / "curves.csv", "log_exposure", table)
    fig.overlay(qa_dir(ID) / "curves.png", table)
"""

from __future__ import annotations

import hashlib
import math
import os
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import pymupdf
from PIL import Image

REPO = Path(__file__).resolve().parents[3]
SCRATCH = Path(os.environ.get("OE_SCRATCH", "~/tmp/open-emulsion")).expanduser()

# Curve name → overlay colour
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


# --------------------------------------------------------------------
# Paths
# --------------------------------------------------------------------


def source(name: str) -> Path:
    """Path of a downloaded datasheet in the scratch source cache."""
    return SCRATCH / "sources" / name


def stock_dir(stock_id: str) -> Path:
    """`data/stocks/<id>`, created on demand."""
    path = REPO / "data" / "stocks" / stock_id
    path.mkdir(parents=True, exist_ok=True)
    return path


def qa_dir(stock_id: str) -> Path:
    """Scratch directory for overlay images of one stock."""
    path = SCRATCH / "qa" / stock_id
    path.mkdir(parents=True, exist_ok=True)
    return path


def sha256(path: Path) -> str:
    """Hex digest of a file, for `[source].sha256`."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


# --------------------------------------------------------------------
# Axes
# --------------------------------------------------------------------


@dataclass(frozen=True)
class Axis:
    """Affine map between a plot coordinate and an axis value.

    The plot coordinate is PDF points (vector) or pixels (raster).
    A log axis is affine in log10(value).
    """

    scale: float  # plot units per value unit (or per decade)
    offset: float  # plot coordinate of value 0 (or of value 1 if log)
    log: bool = False

    @staticmethod
    def fit(pairs: list[tuple[float, float]], log: bool = False) -> Axis:
        """Least-squares axis through `(plot_coordinate, value)` ticks.

        Pass every tick you can read, not just two: a mislabeled or
        misread tick then shows up as a residual and raises.
        """
        plot = np.array([p for p, _ in pairs], dtype=float)
        value = np.array([v for _, v in pairs], dtype=float)
        if log:
            value = np.log10(value)

        scale, offset = np.polyfit(value, plot, 1)
        residual = np.abs(scale * value + offset - plot).max()
        span = np.ptp(plot)
        if residual > 0.004 * span:
            raise ValueError(
                f"ticks are not collinear: residual {residual:.2f} "
                f"over a span of {span:.1f}"
            )

        return Axis(float(scale), float(offset), log)

    def to_plot(self, value):
        """Axis value → plot coordinate."""
        value = np.asarray(value, dtype=float)
        if self.log:
            value = np.log10(value)
        return self.scale * value + self.offset

    def to_value(self, plot):
        """Plot coordinate → axis value."""
        value = (np.asarray(plot, dtype=float) - self.offset) / self.scale
        return 10.0**value if self.log else value


# --------------------------------------------------------------------
# Vector pages
# --------------------------------------------------------------------


class Page:
    """One PDF page: its drawings and its text labels."""

    def __init__(self, pdf: Path, number: int):
        """`number` is zero-based."""
        self.pdf = Path(pdf)
        self.number = number
        self.doc = pymupdf.open(self.pdf)
        self.page = self.doc[number]
        self.drawings = self.page.get_drawings()

    def dump(self, min_items: int = 1, clip=None) -> None:
        """Print every drawing and text label, to locate a figure.

        `clip` = (x0, y0, x1, y1) limits the listing to one figure.
        """
        box = pymupdf.Rect(clip) if clip else self.page.rect

        print(f"# drawings on page {self.number} of {self.pdf.name}")
        for index, drawing in enumerate(self.drawings):
            rect = drawing["rect"]
            if len(drawing["items"]) < min_items or not box.intersects(rect):
                continue

            kinds: dict[str, int] = {}
            for item in drawing["items"]:
                kinds[item[0]] = kinds.get(item[0], 0) + 1

            colour = drawing.get("color") or drawing.get("fill")
            colour = tuple(round(c, 2) for c in colour) if colour else None
            print(
                f"{index:4d} {drawing['type']:2s} "
                f"bbox=({rect.x0:.1f},{rect.y0:.1f},{rect.x1:.1f},{rect.y1:.1f}) "
                f"w={drawing.get('width')} dash={drawing.get('dashes')!r} "
                f"colour={colour} {kinds}"
            )

        print("# labels (centre x, centre y, text)")
        for x0, y0, x1, y1, text, *_ in self.page.get_text("words", clip=box):
            print(f"  ({(x0 + x1) / 2:.1f}, {(y0 + y1) / 2:.1f}) {text!r}")

    def polylines(self, index: int, flatness: int = 24) -> list[np.ndarray]:
        """Subpaths of one drawing as dense `(n, 2)` polylines.

        Béziers are flattened into `flatness` chords each.
        """
        subpaths: list[list[tuple[float, float]]] = []

        def extend(points: list[tuple[float, float]]) -> None:
            joins = subpaths and math.dist(subpaths[-1][-1], points[0]) < 1e-3
            if joins:
                subpaths[-1].extend(points[1:])
            else:
                subpaths.append(list(points))

        for item in self.drawings[index]["items"]:
            kind = item[0]
            if kind == "l":
                extend([tuple(item[1]), tuple(item[2])])
            elif kind == "c":
                extend(_bezier(*(tuple(p) for p in item[1:5]), flatness))
            elif kind == "re":
                r = item[1]
                extend([(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1),
                        (r.x0, r.y1), (r.x0, r.y0)])
            elif kind == "qu":
                q = item[1]
                extend([tuple(q.ul), tuple(q.ur), tuple(q.lr),
                        tuple(q.ll), tuple(q.ul)])

        return [np.array(path, dtype=float) for path in subpaths]

    def render(self, clip, zoom: float = 4.0) -> Image.Image:
        """Rasterize a region of the page (72·zoom dpi)."""
        pixmap = self.page.get_pixmap(
            matrix=pymupdf.Matrix(zoom, zoom), clip=pymupdf.Rect(clip)
        )
        return Image.frombytes("RGB", (pixmap.width, pixmap.height),
                               pixmap.samples)


def _bezier(p0, p1, p2, p3, chords: int) -> list[tuple[float, float]]:
    """Cubic Bézier → `chords + 1` points."""
    t = np.linspace(0.0, 1.0, chords + 1)[:, None]
    points = (
        (1 - t) ** 3 * np.array(p0)
        + 3 * (1 - t) ** 2 * t * np.array(p1)
        + 3 * (1 - t) * t**2 * np.array(p2)
        + t**3 * np.array(p3)
    )
    return [tuple(p) for p in points]


# --------------------------------------------------------------------
# Figures
# --------------------------------------------------------------------


class Figure:
    """A calibrated plot on a vector page."""

    def __init__(self, page: Page, x: Axis, y: Axis):
        self.page = page
        self.x = x
        self.y = y

    def curve(self, *indices: int, clip_x=None) -> list[np.ndarray]:
        """Polylines (plot space) of the drawings that form one curve.

        A curve drawn as several paths (dashes, pieces) takes several
        indices. `clip_x` = (lo, hi) in axis values drops everything
        outside, e.g. a leader line attached to the curve.
        """
        lines = [line for i in indices for line in self.page.polylines(i)]
        if clip_x is None:
            return lines

        lo, hi = sorted(self.x.to_plot(np.array(clip_x)))
        return [
            kept
            for line in lines
            for kept in _split(line, (line[:, 0] >= lo) & (line[:, 0] <= hi))
        ]

    def resample(
        self,
        curves: dict[str, list[np.ndarray]],
        step: float | None = None,
        per_decade: int | None = None,
        tolerance: float = 0.01,
    ) -> Table:
        """Sample curves on one uniform grid of axis values.

        `step` gives a linear grid on multiples of `step`;
        `per_decade` a log grid on 10^(k / per_decade). Cells outside
        a curve stay empty. Where a curve crosses a grid line more
        than once the crossings are averaged; if they differ by more
        than `tolerance` of the y span it is an error.
        """
        lo = min(line[:, 0].min() for c in curves.values() for line in c)
        hi = max(line[:, 0].max() for c in curves.values() for line in c)
        v0, v1 = sorted(self.x.to_value(np.array([lo, hi])))

        if step is not None:
            k = np.arange(math.ceil(v0 / step - 1e-9),
                          math.floor(v1 / step + 1e-9) + 1)
            grid = k * step
        else:
            k = np.arange(math.ceil(math.log10(v0) * per_decade - 1e-9),
                          math.floor(math.log10(v1) * per_decade + 1e-9) + 1)
            grid = 10.0 ** (k / per_decade)

        grid_plot = self.x.to_plot(grid)
        columns = {}
        for name, lines in curves.items():
            plot_y = _crossings(lines, grid_plot,
                                tolerance * abs(self.y.scale), name)
            columns[name] = self.y.to_value(plot_y)

        keep = ~np.all([np.isnan(c) for c in columns.values()], axis=0)
        return Table(grid[keep], {n: c[keep] for n, c in columns.items()})

    def overlay(self, path: Path, table: Table, margin: float = 28.0,
                zoom: float = 4.0) -> Path:
        """Draw the table's points over the page, save a PNG.

        Open the PNG: every dot must sit on its curve, and the first
        and last dots must reach the curve's ends.
        """
        doc = pymupdf.open(self.page.pdf)
        page = doc[self.page.number]

        shape = page.new_shape()
        xs = self.x.to_plot(table.x)
        extent = [xs.min(), xs.max()]
        ys_all = []
        for name, values in table.columns.items():
            ys = self.y.to_plot(values)
            ys_all.extend(ys[~np.isnan(ys)])
            colour = PALETTE.get(name, (1.0, 0.4, 0.0))
            for px, py in zip(xs[::2], ys[::2]):
                if not np.isnan(py):
                    shape.draw_circle((px, py), 0.55)
            shape.finish(color=colour, fill=colour, width=0.1)
        shape.commit()

        clip = (extent[0] - margin, min(ys_all) - margin,
                extent[1] + margin, max(ys_all) + margin)
        pixmap = page.get_pixmap(matrix=pymupdf.Matrix(zoom, zoom),
                                 clip=pymupdf.Rect(clip))
        path.parent.mkdir(parents=True, exist_ok=True)
        pixmap.save(path)
        return path


def _split(line: np.ndarray, mask: np.ndarray) -> list[np.ndarray]:
    """Runs of `line` where `mask` holds (at least two points)."""
    runs, start = [], None
    for i, inside in enumerate(mask):
        if inside and start is None:
            start = i
        elif not inside and start is not None:
            runs.append(line[start:i])
            start = None
    if start is not None:
        runs.append(line[start:])
    return [run for run in runs if len(run) >= 2]


def _crossings(lines: list[np.ndarray], grid_plot: np.ndarray,
               tolerance: float, name: str) -> np.ndarray:
    """Plot-space y where the polylines cross each vertical grid line."""
    out = np.full(len(grid_plot), np.nan)

    for i, gx in enumerate(grid_plot):
        hits = []
        for line in lines:
            x, y = line[:, 0], line[:, 1]
            x0, x1, y0, y1 = x[:-1], x[1:], y[:-1], y[1:]
            lo, hi = np.minimum(x0, x1), np.maximum(x0, x1)

            # Half-open segments: a shared vertex counts once
            crossing = (lo <= gx) & (gx < hi)
            t = (gx - x0[crossing]) / (x1[crossing] - x0[crossing])
            hits.extend(y0[crossing] + t * (y1[crossing] - y0[crossing]))

            # The curve's very last vertex belongs to it too
            ends = max(x[0], x[-1])
            if gx == ends:
                hits.append(y[0] if x[0] == ends else y[-1])

        if not hits:
            continue
        if np.ptp(hits) > tolerance:
            raise ValueError(
                f"curve {name!r} is multi-valued at plot x={gx:.1f}: "
                f"{np.round(hits, 2)}. Clip it or split the drawing."
            )
        out[i] = float(np.mean(hits))

    return out


# --------------------------------------------------------------------
# Raster figures
# --------------------------------------------------------------------


class RasterFigure:
    """A calibrated plot that only exists as pixels.

    Axes map pixel coordinates of `image` to values. Trace a curve by
    colour, then resample like a vector figure.
    """

    def __init__(self, image: Image.Image, x: Axis, y: Axis):
        self.image = image.convert("RGB")
        self.pixels = np.asarray(self.image).astype(float) / 255.0
        self.x = x
        self.y = y

    def trace(self, colour, tolerance: float = 0.25, box=None,
              max_thickness: int = 40) -> list[np.ndarray]:
        """Centre line of the pixels within `tolerance` of `colour`.

        `box` = (x0, y0, x1, y1) in pixels limits the search. A column
        whose matching pixels span more than `max_thickness` rows
        (two curves of one colour, a label) is skipped, so the trace
        breaks there instead of averaging two curves.
        """
        x0, y0, x1, y1 = box or (0, 0, *self.image.size)
        region = self.pixels[y0:y1, x0:x1]
        distance = np.linalg.norm(region - np.array(colour, float), axis=2)
        mask = distance < tolerance

        points = []
        for column in range(mask.shape[1]):
            rows = np.flatnonzero(mask[:, column])
            if len(rows) == 0 or np.ptp(rows) > max_thickness:
                points.append((np.nan, np.nan))
                continue
            points.append((x0 + column + 0.5, y0 + rows.mean() + 0.5))

        line = np.array(points)
        return _split(line, ~np.isnan(line[:, 0]))

    resample = Figure.resample

    def overlay(self, path: Path, table: Table, scale: int = 2) -> Path:
        """Draw the table's points over the image, save a PNG."""
        size = (self.image.width * scale, self.image.height * scale)
        canvas = np.asarray(self.image.resize(size, Image.LANCZOS)).copy()

        xs = self.x.to_plot(table.x) * scale
        for name, values in table.columns.items():
            ys = self.y.to_plot(values) * scale
            colour = np.array(PALETTE.get(name, (1.0, 0.4, 0.0))) * 255
            for px, py in zip(xs[::2], ys[::2]):
                if np.isnan(py):
                    continue
                cx, cy = int(round(px)), int(round(py))
                canvas[max(cy - 1, 0):cy + 2, max(cx - 1, 0):cx + 2] = colour

        path.parent.mkdir(parents=True, exist_ok=True)
        Image.fromarray(canvas).save(path)
        return path


# --------------------------------------------------------------------
# Tables
# --------------------------------------------------------------------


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


def write_csv(path: Path, abscissa: str, table: Table,
              order: list[str] | None = None) -> Path:
    """Write a table in the `data/README.md` CSV convention."""
    names = order or list(table.columns)
    integer = abscissa == "wavelength_nm"

    rows = [",".join([abscissa, *names])]
    for i, x in enumerate(table.x):
        head = f"{int(round(x))}" if integer else f"{x:.4f}".rstrip("0").rstrip(".")
        if head == "-0":
            head = "0"
        cells = [
            "" if np.isnan(table.columns[n][i]) else f"{table.columns[n][i]:.4f}"
            for n in names
        ]
        rows.append(",".join([head, *cells]))

    path.write_text("\n".join(rows) + "\n")
    return path
