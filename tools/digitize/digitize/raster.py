"""Raster figures: curves traced from pixels.

Two tracers, for the two kinds of bitmap figure:

- `trace_hue`: colour charts. A curve is the pixels of its hue; where
  it runs under another curve the columns are dropped, not read
  off-centre.
- `trace_stroke`: black-and-white bitmaps, where curve and grid differ
  by thickness only. A curve is followed along its stroke from a seed
  pixel.

Both return pixel-centre coordinates: column `c` is x = c + 0.5.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

from .axes import Axis
from .plot import EVERY, OTHER, PALETTE, RIM, Curve, Plot, runs
from .table import Table

Box = tuple[int, int, int, int]

# Overlays: longer side of the saved PNG and radius of a dot, pixels
OVERLAY_SIZE = 1600
DOT_RADIUS = 3

# --------------------------------------------------------------------
# Hue tracing
# --------------------------------------------------------------------

# Hue (degrees) of the colours chart curves are drawn in
HUES = {"red": 0, "yellow": 60, "green": 120, "cyan": 180, "blue": 240,
        "magenta": 300}

# A pixel belongs to a curve when its hue is this close (degrees) and
# it is this saturated: grey grid lines, black text and the pale rim
# of an anti-aliased stroke stay out, JPEG noise on the stroke stays in
HUE_WIDTH = 30.0
CURVE_SATURATION = 0.35

# Any pixel of another hue that is this saturated is foreign ink:
# other curves and the blends where two strokes meet (chroma
# subsampling smears those over a few pixels)
INK_SATURATION = 0.2

# Rows above and below a stroke searched for foreign ink
TOUCH = 4

# Free columns the expected stroke thickness is taken from, and the
# columns dropped on each side of a hidden one: a stroke thins out
# gradually towards a crossing
NEIGHBOURS = 9
TAPER = 3


class RasterFigure(Plot):
    """A calibrated plot that only exists as pixels."""

    def __init__(self, image: Image.Image, x: Axis, y: Axis):
        """Axes map pixel coordinates of `image` to values."""
        super().__init__(x, y)
        self.image = image.convert("RGB")
        self.pixels = np.asarray(self.image).astype(float) / 255.0

        self._hue, self._saturation = _hue_saturation(self.pixels)
        self._strokes: dict[int, np.ndarray] = {}

    def trace_hue(self, hue: str, box: Box | None = None,
                  bridge: int = 0) -> Curve:
        """Centre line of the curve drawn in one colour of `HUES`.

        Column by column, the centre of the curve's pixels. A column
        where another curve touches this one and its stroke is
        thinner than next to the crossing is partly hidden: it is
        dropped.

        Args:
            hue: Name of the curve's colour, a key of `HUES`.
            box: `(x0, y0, x1, y1)` in pixels: the inside of the
                frame.
            bridge: Longest gap, in columns, closed with a straight
                chord (a curve passing under another one). Longer
                gaps stay open.
        """
        distance = np.abs((self._hue - HUES[hue] + 180.0) % 360.0 - 180.0)
        own = (self._saturation >= CURVE_SATURATION) & (distance <= HUE_WIDTH)
        foreign = (self._saturation >= INK_SATURATION) & (distance > HUE_WIDTH)

        box = box or (0, 0, own.shape[1], own.shape[0])
        return _bridged(_centre_line(own, foreign, box), bridge)

    def trace_stroke(self, seed: tuple[float, float], min_width: int,
                     box: Box | None = None, memory: int = 8,
                     patience: int = 60) -> Curve:
        """Centre line of the black stroke that passes through `seed`.

        The curve must be single-valued in x. Column by column, both
        ways from the seed, the walk takes the vertical ink run
        nearest to where the last `memory` columns point, and records
        its middle. A run much longer than the previous one means
        another stroke has merged into it: such columns record
        nothing, so the polyline bridges a crossing with one chord.

        Args:
            seed: `(x, y)` pixel on the stroke, away from any
                crossing.
            min_width: Thinnest ink, in pixels, that is a curve.
                Thinner ink (grid lines, leader lines, light text)
                is ignored.
            box: `(x0, y0, x1, y1)` the walk may not leave.
            memory: Columns the slope is taken over.
            patience: Columns without a usable run before the walk
                ends.

        Returns:
            One polyline, left to right.
        """
        if min_width not in self._strokes:
            self._strokes[min_width] = _thick_ink(self.image, min_width)

        mask = self._strokes[min_width]
        box = box or (0, 0, mask.shape[1], mask.shape[0])
        return _followed(mask, seed, box, memory, patience)

    def overlay(self, path: Path, table: Table) -> Path:
        """Draw the table's points over the image, save a PNG, report.

        Open the PNG: every dot must sit on its curve. A dot is a
        disc in its column's `PALETTE` colour with a black rim.

        The image is resized to `OVERLAY_SIZE` first: a small chart
        is enlarged, a 600 dpi render reduced.
        """
        scale = OVERLAY_SIZE / max(self.image.size)
        size = (round(self.image.width * scale),
                round(self.image.height * scale))
        canvas = self.image.resize(size, Image.LANCZOS)
        draw = ImageDraw.Draw(canvas)
        rim = _rgb(RIM)

        xs = self.x.to_plot(table.x) * scale
        for name, values in table.columns.items():
            ys = self.y.to_plot(values) * scale
            fill = _rgb(PALETTE.get(name, OTHER))

            for px, py in zip(xs[::EVERY], ys[::EVERY]):
                if np.isnan(py):
                    continue
                draw.ellipse((px - DOT_RADIUS, py - DOT_RADIUS,
                              px + DOT_RADIUS, py + DOT_RADIUS),
                             fill=fill, outline=rim)

        path.parent.mkdir(parents=True, exist_ok=True)
        canvas.save(path)

        self.report(path.stem, table)
        return path


def _rgb(colour: tuple[float, float, float]) -> tuple[int, ...]:
    """A 0..1 colour as 8-bit RGB."""
    return tuple(round(255 * c) for c in colour)


# --------------------------------------------------------------------
# Hue tracing: internals
# --------------------------------------------------------------------


def _hue_saturation(rgb: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """HSV hue (degrees) and saturation of every pixel."""
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    top, bottom = rgb.max(axis=2), rgb.min(axis=2)
    chroma = top - bottom

    with np.errstate(divide="ignore", invalid="ignore"):
        hue = np.select(
            [chroma == 0, top == r, top == g],
            [0.0, ((g - b) / chroma) % 6.0, (b - r) / chroma + 2.0],
            default=(r - g) / chroma + 4.0,
        ) * 60.0
        saturation = np.where(top > 0, chroma / top, 0.0)

    return hue, saturation


def _centre_line(own: np.ndarray, foreign: np.ndarray, box: Box) -> Curve:
    """Runs of column centres of `own`, without the hidden columns."""
    x0, y0, x1, y1 = box
    columns = np.arange(x0, x1)

    centre = np.full(len(columns), np.nan)
    thickness = np.zeros(len(columns))
    touched = np.zeros(len(columns), dtype=bool)

    for i, x in enumerate(columns):
        rows = y0 + np.flatnonzero(own[y0:y1, x])
        if len(rows) == 0:
            continue

        centre[i] = rows.mean() + 0.5
        thickness[i] = len(rows)

        near = foreign[max(rows.min() - TOUCH, 0):rows.max() + TOUCH + 1, x]
        touched[i] = near.any()

    for i in np.flatnonzero(_hidden(centre, thickness, touched)):
        near = slice(max(i - TAPER, 0), i + TAPER + 1)
        centre[near] = np.where(touched[near], np.nan, centre[near])

    points = np.column_stack([columns + 0.5, centre])
    return runs(points, ~np.isnan(centre))


def _hidden(centre: np.ndarray, thickness: np.ndarray,
            touched: np.ndarray) -> np.ndarray:
    """Touched columns whose stroke is thinner than it should be.

    The thickness to expect is the median of the nearest columns no
    other curve touches.
    """
    free = np.flatnonzero(~np.isnan(centre) & ~touched)
    hidden = np.zeros(len(centre), dtype=bool)

    for i in np.flatnonzero(touched & ~np.isnan(centre)):
        if len(free) == 0:
            hidden[i] = True
            continue

        nearest = free[np.argsort(np.abs(free - i))[:NEIGHBOURS]]
        expected = np.median(thickness[nearest])
        hidden[i] = thickness[i] < expected - max(2.0, 0.08 * expected)

    return hidden


def _bridged(lines: Curve, limit: int) -> Curve:
    """Join consecutive runs separated by at most `limit` columns."""
    joined: Curve = []
    for line in lines:
        if joined and line[0, 0] - joined[-1][-1, 0] <= limit + 1:
            joined[-1] = np.vstack([joined[-1], line])
        else:
            joined.append(line)

    return joined


# --------------------------------------------------------------------
# Stroke following: internals
# --------------------------------------------------------------------


def _thick_ink(image: Image.Image, min_width: int) -> np.ndarray:
    """Ink at least `min_width` px thick in every direction.

    A morphological opening with a disc: erode, then dilate.
    """
    ink = np.asarray(image.convert("L")) < 128
    radius = (min_width - 1) / 2
    reach = int(np.ceil(radius))
    offsets = [(dy, dx)
               for dy in range(-reach, reach + 1)
               for dx in range(-reach, reach + 1)
               if dy * dy + dx * dx <= radius * radius]

    def shifted(mask: np.ndarray, dy: int, dx: int) -> np.ndarray:
        padded = np.pad(mask, reach)
        h, w = mask.shape
        return padded[reach + dy:reach + dy + h, reach + dx:reach + dx + w]

    eroded = np.logical_and.reduce(
        [shifted(ink, dy, dx) for dy, dx in offsets]
    )
    return np.logical_or.reduce(
        [shifted(eroded, dy, dx) for dy, dx in offsets]
    )


def _nearest_run(mask: np.ndarray, column: int, y: float, box: Box):
    """`(top, bottom, distance)` of the ink run of a column nearest `y`.

    None for a column without ink.
    """
    _, y0, _, y1 = box
    rows = np.flatnonzero(mask[y0:y1, column]) + y0
    if len(rows) == 0:
        return None

    breaks = np.flatnonzero(np.diff(rows) > 1)
    tops = np.r_[rows[0], rows[breaks + 1]]
    bottoms = np.r_[rows[breaks], rows[-1]]

    distance = np.maximum(np.maximum(tops - y, y - bottoms), 0.0)
    i = int(np.argmin(distance))
    return tops[i], bottoms[i], distance[i]


def _followed(mask: np.ndarray, seed: tuple[float, float], box: Box,
              memory: int, patience: int) -> Curve:
    """Walk a stroke both ways from its seed, see `trace_stroke`."""
    column = int(round(seed[0]))
    first = _nearest_run(mask, column, seed[1], box)
    if first is None or first[2] > 2:
        raise ValueError(f"no ink at seed {seed}")

    origin = (float(column), (first[0] + first[1] + 1) / 2)
    thickness = first[1] - first[0] + 1

    right = _walked(mask, origin, thickness, +1, box, memory, patience)
    left = _walked(mask, origin, thickness, -1, box, memory, patience)
    return [np.array([*reversed(left[1:]), *right])]


def _walked(mask: np.ndarray, origin: tuple[float, float], thickness,
            step: int, box: Box, memory: int,
            patience: int) -> list[tuple[float, float]]:
    """Stroke middles from `origin` towards one side, `origin` first."""
    x0, y0, x1, y1 = box
    trail = [origin]
    x, y, slope, lost = int(origin[0]), origin[1], 0.0, 0

    while lost <= patience:
        x += step
        if not x0 <= x < x1:
            break

        y += slope
        if not y0 <= y < y1:
            break

        run = _nearest_run(mask, x, y, box)
        if run is None or run[2] > max(3.0, 0.5 * thickness):
            lost += 1                              # past the end
            continue

        size = run[1] - run[0] + 1
        if size > 1.5 * thickness + 2:
            lost += 1                              # a crossing
            continue

        y, thickness, lost = (run[0] + run[1] + 1) / 2, size, 0
        trail.append((float(x), y))
        if len(trail) > memory:
            (xa, ya), (xb, yb) = trail[-1 - memory], trail[-1]
            slope = (yb - ya) / abs(xb - xa)

    return trail
