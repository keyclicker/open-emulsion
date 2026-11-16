"""Helpers shared by the Fujifilm colour negative recipes.

Four things the Fuji sheets need that `digitize` does not do yet:

- `fit_axis`: Fuji's still-film sheets are redrawn by hand in a
  drawing program, and the grid lines of a figure sit up to ~1.5 % of
  the axis length off a regular scale. `Axis.fit` rejects that (its
  limit is 0.4 %), so the recipes fit the same least-squares line
  through every printed tick with a wider limit and print the
  residual, which goes into the `notes` of the figure in `stock.toml`.
- `derotated`: brochure pages that carry /Rotate.
- `outlined`, `dotted`: sheets whose strokes are stored as filled
  outlines.
- `stroke_mask`, `follow_stroke`, `raster_overlay`: black-and-white
  bitmap figures, where curves and grid differ by thickness only.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pymupdf
from PIL import Image

from digitize import PALETTE, SCRATCH, Axis, Figure, RasterFigure, Table


def fit_axis(pairs: list[tuple[float, float]], log: bool = False,
             limit: float = 0.015, name: str = "") -> Axis:
    """`Axis.fit` for hand-drawn grids: least squares, wider limit.

    Args:
        pairs: `(plot_coordinate, value)` of every printed tick.
        log: fit in log10(value).
        limit: largest accepted residual, as a fraction of the span
            of the ticks.
        name: label for the printed residual report.

    Raises:
        ValueError: a tick is further than `limit` off the line, which
            means a misread label rather than a sloppy grid.
    """
    plot = np.array([p for p, _ in pairs], dtype=float)
    value = np.array([v for _, v in pairs], dtype=float)
    if log:
        value = np.log10(value)

    scale, offset = np.polyfit(value, plot, 1)
    residual = np.abs(scale * value + offset - plot).max()
    span = np.ptp(plot)
    if residual > limit * span:
        raise ValueError(
            f"{name}: ticks are not collinear: residual {residual:.2f} "
            f"over a span of {span:.1f}"
        )

    unit = "decade" if log else "unit"
    print(f"{name}: {len(pairs)} ticks, worst residual {residual:.2f} pt "
          f"= {residual / abs(scale):.4f} {unit} "
          f"({100 * residual / span:.2f} % of the tick span)")
    return Axis(float(scale), float(offset), log)


def derotated(pdf: Path) -> Path:
    """Copy of `pdf` with every page's /Rotate baked into its content.

    `Page` reads drawings in unrotated coordinates but renders the
    rotated page, so on a rotated page curves and overlays disagree.
    The copy goes to the scratch cache; the source file is untouched.
    The crop box is widened to the media box first: with a crop box
    set, `remove_rotation` shifts the content partly off the page.
    """
    out = SCRATCH / "derotated" / Path(pdf).name
    if not out.exists():
        out.parent.mkdir(parents=True, exist_ok=True)
        doc = pymupdf.open(pdf)
        for page in doc:
            page.set_cropbox(page.mediabox)
            page.remove_rotation()
        doc.save(out)

    return out


def subpath(fig: Figure, index: int, k: int) -> list[np.ndarray]:
    """Subpath `k` of a drawing that holds several curves in one path."""
    return [fig.page.polylines(index)[k]]


def outlined(fig: Figure, index: int, trim: float = 0.8) -> list[np.ndarray]:
    """Both edges of a curve that the PDF stores as a filled outline.

    Some sheets carry every stroke converted to its outline: a curve
    is then a closed polygon around the line, not the line. Its upper
    and lower edges are returned; `Figure.resample` averages the two
    crossings at each grid line, which is the centre of the stroke.
    Pass it a `tolerance` above the stroke's vertical thickness.

    `trim` (plot units, about one stroke width) cuts the end caps
    off, where a grid line would cross a cap instead of both edges.
    """
    lines = fig.page.polylines(index)
    lo = min(line[:, 0].min() for line in lines) + trim
    hi = max(line[:, 0].max() for line in lines) - trim
    return fig.curve(index, clip_x=tuple(fig.x.to_value(np.array([lo, hi]))))


def dotted(fig: Figure, index: int) -> list[np.ndarray]:
    """Centre line of a dotted curve stored as one outline per dot.

    The dots' centroids, joined in order of x: the curve must be
    single-valued in x.
    """
    dots = fig.page.polylines(index)
    centres = [dot[:-1].mean(axis=0) for dot in dots if len(dot) > 2]
    return [np.array(sorted(centres, key=lambda c: c[0]))]


# --------------------------------------------------------------------
# Black-and-white raster figures
# --------------------------------------------------------------------


def stroke_mask(image: Image.Image, min_width: int) -> np.ndarray:
    """Ink at least `min_width` px thick in every direction.

    A morphological opening with a disc: it drops grid lines, leader
    lines and light text and keeps the heavier curve strokes of a
    black-and-white figure, which `RasterFigure.trace` cannot tell
    apart by colour.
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

    eroded = np.logical_and.reduce([shifted(ink, dy, dx) for dy, dx in offsets])
    return np.logical_or.reduce([shifted(eroded, dy, dx) for dy, dx in offsets])


def follow_stroke(mask: np.ndarray, seed: tuple[float, float],
                  box: tuple[int, int, int, int] | None = None,
                  memory: int = 8, patience: int = 60) -> list[np.ndarray]:
    """Centre line of the stroke of `mask` that passes through `seed`.

    The curve must be single-valued in x. Column by column, both ways
    from the seed, the walk takes the vertical ink run nearest to
    where the last `memory` columns point, and records its middle. A
    run much longer than the previous one means another stroke has
    merged into it: such columns record nothing, so the polyline
    bridges a crossing with one chord.

    Args:
        mask: thick ink, from `stroke_mask`.
        seed: `(x, y)` pixel on the stroke, away from any crossing.
        box: `(x0, y0, x1, y1)` the walk may not leave.
        memory: columns the slope is taken over.
        patience: columns without a usable run before the walk ends.

    Returns:
        One `(n, 2)` polyline of pixel centres (x, y), left to right.
    """
    h, w = mask.shape
    x0, y0, x1, y1 = box or (0, 0, w, h)

    def nearest_run(column: int, y: float):
        """`(top, bottom, distance)` of the ink run nearest to `y`."""
        rows = np.flatnonzero(mask[y0:y1, column]) + y0
        if len(rows) == 0:
            return None

        breaks = np.flatnonzero(np.diff(rows) > 1)
        tops = np.r_[rows[0], rows[breaks + 1]]
        bottoms = np.r_[rows[breaks], rows[-1]]
        distance = np.maximum(np.maximum(tops - y, y - bottoms), 0.0)
        i = int(np.argmin(distance))
        return tops[i], bottoms[i], distance[i]

    column = int(round(seed[0]))
    first = nearest_run(column, seed[1])
    if first is None or first[2] > 2:
        raise ValueError(f"no ink at seed {seed}")
    origin = (float(column), (first[0] + first[1] + 1) / 2)

    def walk(step: int) -> list[tuple[float, float]]:
        trail = [origin]
        thickness = first[1] - first[0] + 1
        x, y, slope, lost = column, origin[1], 0.0, 0

        while lost <= patience:
            x += step
            if not x0 <= x < x1:
                break

            y += slope
            if not y0 <= y < y1:
                break

            run = nearest_run(x, y)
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

    right, left = walk(+1), walk(-1)
    return [np.array([*reversed(left[1:]), *right])]


def raster_overlay(fig: RasterFigure, path: Path, table: Table,
                   radius: int = 4, shrink: int = 2) -> Path:
    """`RasterFigure.overlay` for large scans: bigger dots, smaller file."""
    canvas = np.asarray(fig.image).copy()
    h, w = canvas.shape[:2]

    xs = fig.x.to_plot(table.x)
    for name, values in table.columns.items():
        ys = fig.y.to_plot(values)
        colour = np.array(PALETTE.get(name, (1.0, 0.4, 0.0))) * 255
        for px, py in zip(xs[::2], ys[::2]):
            if np.isnan(py):
                continue
            cx, cy = int(round(px)), int(round(py))
            canvas[max(cy - radius, 0):min(cy + radius + 1, h),
                   max(cx - radius, 0):min(cx + radius + 1, w)] = colour

    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(canvas).reduce(shrink).save(path)
    return path


def report(table: Table, name: str) -> None:
    """Print each column's extent and extremes, to sanity-check a figure."""
    for column, values in table.columns.items():
        valid = ~np.isnan(values)
        x, y = table.x[valid], values[valid]
        peak = x[np.argmax(y)]
        print(f"{name}.{column}: x {x[0]:g}..{x[-1]:g}, "
              f"min {y.min():.3f}, max {y.max():.3f} at {peak:g}")
