"""Helpers shared by the print-material recipes (Fuji print films and
RA-4 papers).

Candidates for `digitize/`: `fit_traced` (hand-drawn grids),
`embedded_image` (trace a figure at the resolution it was stored in),
`colour_masks` + `foreign_ink` + `trace_mask` (raster curves picked
by hue, skipping columns hidden under another curve) and
`overlay_dark`.
"""

from __future__ import annotations

import io
from pathlib import Path

import numpy as np
from PIL import Image

from digitize import Axis, Page, RasterFigure, Table

# --------------------------------------------------------------------
# Axes
# --------------------------------------------------------------------


def fit_traced(pairs: list[tuple[float, float]], log: bool = False,
               tolerance: float = 0.02) -> Axis:
    """Least-squares axis through grid lines that were redrawn by hand.

    `Axis.fit` rejects ticks more than 0.4 % of the span off a line,
    which catches a misread tick on a plotted figure. Fuji's brochures
    are traced in Illustrator: grid lines sit up to ~1 pt off a
    regular scale. The fit averages that out; reading from line to
    line instead would put a kink into the curve at every grid line.

    Pass only the lines that span the curves when the rest of the grid
    is visibly off scale. `tolerance` is a fraction of the span.
    """
    plot = np.array([p for p, _ in pairs], dtype=float)
    value = np.array([v for _, v in pairs], dtype=float)
    if log:
        value = np.log10(value)

    scale, offset = np.polyfit(value, plot, 1)
    residual = np.abs(scale * value + offset - plot).max()
    span = np.ptp(plot)
    if residual > tolerance * span:
        raise ValueError(
            f"grid lines are too far off a line: residual {residual:.2f} "
            f"over a span of {span:.1f}"
        )

    return Axis(float(scale), float(offset), log)


# --------------------------------------------------------------------
# Raster figures
# --------------------------------------------------------------------


def embedded_image(page: Page, xref: int) -> Image.Image:
    """An image object of the PDF at its stored resolution.

    Tracing the stored pixels avoids resampling the figure a second
    time through `Page.render`.
    """
    data = page.doc.extract_image(xref)
    return Image.open(io.BytesIO(data["image"])).convert("RGB")


# Hue (degrees) of the colours chart curves are drawn in
HUES = {"red": 0, "yellow": 60, "green": 120, "cyan": 180, "blue": 240,
        "magenta": 300}


def colour_masks(image: Image.Image, names: tuple[str, ...],
                 tolerance: float = 30.0,
                 min_saturation: float = 0.35) -> dict[str, np.ndarray]:
    """Boolean masks of the coloured curves of a chart image.

    A pixel belongs to a colour of `HUES` when its hue is within
    `tolerance` degrees of it and it is saturated enough: grey grid
    lines, black text and the pale rim of an anti-aliased stroke stay
    out, JPEG noise on the stroke stays in.
    """
    hue, saturation = _hue_saturation(image)
    return {
        name: (saturation >= min_saturation)
        & (_hue_distance(hue, HUES[name]) <= tolerance)
        for name in names
    }


def foreign_ink(image: Image.Image, name: str, tolerance: float = 30.0,
                min_saturation: float = 0.2) -> np.ndarray:
    """Coloured pixels that are not of the curve `name`.

    Other curves and the blends where two strokes meet (chroma
    subsampling smears those over a few pixels). `trace_mask` takes it
    as `others` to tell where the curve runs under another one.
    """
    hue, saturation = _hue_saturation(image)
    return (saturation >= min_saturation) & (
        _hue_distance(hue, HUES[name]) > tolerance
    )


def _hue_saturation(image: Image.Image) -> tuple[np.ndarray, np.ndarray]:
    """HSV hue (degrees) and saturation of every pixel."""
    rgb = np.asarray(image.convert("RGB")).astype(float) / 255.0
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


def _hue_distance(hue: np.ndarray, target: float) -> np.ndarray:
    """Angle between hues, 0 to 180 degrees."""
    return np.abs((hue - target + 180.0) % 360.0 - 180.0)


def trace_mask(mask: np.ndarray, others: np.ndarray | None = None,
               box=None, bridge: int = 0) -> list[np.ndarray]:
    """Centre line of one curve in a boolean pixel mask.

    Column by column, the centre of the curve's pixels (pixel-centre
    coordinates, like `RasterFigure.trace`). `others` marks the pixels
    of the other curves: a column where one of them touches this
    curve and its stroke is thinner than next to the crossing is
    partly hidden, so it is dropped instead of read off-centre.
    Gaps of up to `bridge` columns are closed with a straight chord
    (a curve passing under another one); longer gaps stay open.
    """
    x0, y0, x1, y1 = box or (0, 0, mask.shape[1], mask.shape[0])
    columns = np.arange(x0, x1)

    centre = np.full(len(columns), np.nan)
    thickness = np.zeros(len(columns))
    touched = np.zeros(len(columns), dtype=bool)

    for i, x in enumerate(columns):
        rows = y0 + np.flatnonzero(mask[y0:y1, x])
        if len(rows) == 0:
            continue

        centre[i] = rows.mean() + 0.5
        thickness[i] = len(rows)
        if others is not None:
            near = others[max(rows.min() - 4, 0):rows.max() + 5, x]
            touched[i] = near.any()

    # Stroke thickness to expect: median of the nearest free columns
    free = np.flatnonzero(~np.isnan(centre) & ~touched)
    hidden = np.zeros(len(columns), dtype=bool)
    for i in np.flatnonzero(touched & ~np.isnan(centre)):
        if len(free) == 0:
            hidden[i] = True
            continue

        nearest = free[np.argsort(np.abs(free - i))[:9]]
        expected = np.median(thickness[nearest])
        hidden[i] = thickness[i] < expected - max(2.0, 0.08 * expected)

    # The stroke thins out gradually towards a crossing: drop the
    # touched columns next to a hidden one as well
    for i in np.flatnonzero(hidden):
        near = slice(max(i - 3, 0), i + 4)
        centre[near] = np.where(touched[near], np.nan, centre[near])

    points = np.column_stack([columns + 0.5, centre])
    runs = _runs(points, ~np.isnan(centre))
    return _bridge(runs, bridge)


def _bridge(runs: list[np.ndarray], limit: int) -> list[np.ndarray]:
    """Join consecutive runs separated by at most `limit` columns."""
    joined: list[np.ndarray] = []
    for run in runs:
        if joined and run[0, 0] - joined[-1][-1, 0] <= limit + 1:
            joined[-1] = np.vstack([joined[-1], run])
        else:
            joined.append(run)
    return joined


def _runs(line: np.ndarray, mask: np.ndarray) -> list[np.ndarray]:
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


def overlay_dark(figure: RasterFigure, path: Path, table: Table,
                 scale: int = 3, every: int = 2) -> Path:
    """Overlay for charts whose curves have the palette's own colours.

    `RasterFigure.overlay` paints a cyan dot on a cyan curve; this one
    paints black dots, so they show on any saturated stroke.
    """
    size = (figure.image.width * scale, figure.image.height * scale)
    canvas = np.asarray(figure.image.resize(size, Image.LANCZOS)).copy()

    xs = figure.x.to_plot(table.x) * scale
    for values in table.columns.values():
        ys = figure.y.to_plot(values) * scale
        for px, py in zip(xs[::every], ys[::every]):
            if np.isnan(py):
                continue
            cx, cy = int(round(px)), int(round(py))
            canvas[max(cy - 1, 0):cy + 2, max(cx - 1, 0):cx + 2] = 0

    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(canvas).save(path)
    return path
