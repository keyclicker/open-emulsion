"""Kodak Wratten 2 filters, from Kodak's own data sheets.

kodak.com publishes one sheet per filter or filter series: a plot of
diffuse density against wavelength, exported from a spreadsheet as
vector art. There is no table, so the curves are read off the plot
with `tools/digitize`, in two ways:

- line charts of 2019 (85 and 81 series) draw one vertex per table
  row: the vertices are the table, read on its own grid;
- scatter charts of 2008 (2B, 2E, 80 series, No. 96) have dense
  vertices that are not on a grid: resampled to 2 nm;
- the CC sheets of 2019 carry their dashed curves as filled outlines:
  the middle of each dash is sampled every 2 nm and the gaps between
  dashes are bridged linearly.

Every sheet writes an overlay PNG to `~/tmp/open-emulsion/qa/reference/`.
Look at it: the dots must sit on the curves.
"""

import sys

import numpy as np
import pymupdf

from common import REPO, OUT, SCRATCH, fetch

sys.path.insert(0, str(REPO / "tools" / "digitize"))

from digitize import Axis, Figure, Page, Table, write_csv  # noqa: E402

SHEETS = "https://www.kodak.com/content/products-brochures/Film/"
QA = SCRATCH / "qa" / "reference"

# Curves are the only thick strokes of a sheet: grid lines are hairlines
CURVE_WIDTH = 1.9
CURVE_ITEMS = 20

# On a CC sheet the curves are the only fills with this many segments
OUTLINE_ITEMS = 100

# Sampling step of a dashed outline, and the longest run without
# samples that is still a gap between two dashes
SAMPLE_NM = 0.5
DASH_GAP_NM = 8


def sheet(name: str) -> Page:
    """Download a sheet and open it upright.

    Half of the sheets are landscape pages stored rotated; a derotated
    copy puts their drawings in the same frame as their text.
    """
    source = fetch("kodak_filters", SHEETS + name)
    upright = source.with_name(f"upright_{name}")

    doc = pymupdf.open(source)
    doc[0].remove_rotation()
    doc.save(upright)

    return Page(upright, 0)


def frame(page: Page) -> tuple[float, float, float, float]:
    """Plot area (x0, y0, x1, y1): the extent of the long grid lines."""
    xs, ys = [], []
    for drawing in page.drawings:
        for item in drawing["items"]:
            if item[0] != "l":
                continue

            (ax, ay), (bx, by) = item[1], item[2]
            if abs(ax - bx) < 0.01 and abs(ay - by) > 200:
                xs.append(ax)
                ys += [ay, by]
            if abs(ay - by) < 0.01 and abs(ax - bx) > 200:
                ys.append(ay)
                xs += [ax, bx]

    return min(xs), min(ys), max(xs), max(ys)


def curves(page: Page) -> list[int]:
    """Indices of the plotted curves, in drawing order."""
    return [
        index
        for index, drawing in enumerate(page.drawings)
        if drawing["type"] == "s"
        and (drawing.get("width") or 0) >= CURVE_WIDTH
        and len(drawing["items"]) >= CURVE_ITEMS
    ]


def density_axis(page: Page, top: float) -> Axis:
    """Density axis: 0 at the bottom of the frame, `top` at its top."""
    _, y0, _, y1 = frame(page)
    return Axis.fit([(y1, 0.0), (y0, top)])


def scatter(name: str, wavelengths: tuple[int, int], column: str,
            count: int | None = None) -> Table:
    """A 2008 sheet: one solid curve on a numeric wavelength axis.

    The curve is every thick stroke of the sheet, or the first `count`
    of them where other strokes are not part of it.
    """
    page = sheet(name)
    x0, _, x1, _ = frame(page)

    figure = Figure(
        page,
        x=Axis.fit([(x0, wavelengths[0]), (x1, wavelengths[1])]),
        y=density_axis(page, 3.0),
    )
    indices = curves(page)[:count]
    table = figure.resample({column: figure.curve(*indices)}, step=2)

    figure.overlay(QA / f"{name}.png", table)
    return table


def line_chart(name: str, columns: list[str], step: int, top: float) -> Table:
    """A 2019 sheet: a line chart, one vertex per table row, 400-700 nm.

    A line chart places its points by row, not by value, so wavelength
    comes from the vertex index and only density is read off the plot.
    """
    page = sheet(name)
    y = density_axis(page, top)
    grid = np.arange(400, 700 + step, step, dtype=float)

    indices = curves(page)
    if len(indices) != len(columns):
        raise ValueError(f"{name}: {len(indices)} curves for {columns}")

    table = Table(grid, {})
    for column, index in zip(columns, indices):
        (vertices,) = page.polylines(index)
        if len(vertices) != len(grid):
            raise ValueError(f"{name}: {column} has {len(vertices)} vertices")

        table.columns[column] = y.to_value(vertices[:, 1])

    x = Axis.fit([(vertices[0, 0], grid[0]), (vertices[-1, 0], grid[-1])])
    Figure(page, x, y).overlay(QA / f"{name}.png", table)
    return table


def label_axis(page: Page, values: list[str], vertical: bool) -> Axis:
    """Axis through the centres of the tick labels `values`.

    The CC sheets draw their grid as filled hairlines and their curves
    half a category off the frame, so the labels are the calibration:
    each one is centred on its tick.
    """
    pairs = []
    for x0, y0, x1, y1, text, *_ in page.page.get_text("words"):
        if text in values:
            centre = (y0 + y1) / 2 if vertical else (x0 + x1) / 2
            pairs.append((centre, float(text)))

    if len(pairs) != len(values):
        raise ValueError(f"found {len(pairs)} of {len(values)} tick labels")
    return Axis.fit(pairs)


def bridge(table: Table) -> Table:
    """Fill the gaps between the dashes of a dashed curve, linearly.

    Only runs of empty cells no longer than `DASH_GAP_NM` with a
    sample on both sides are filled: the ends of a curve stay empty.
    """
    step = table.x[1] - table.x[0]

    for name, values in table.columns.items():
        known = np.flatnonzero(~np.isnan(values))
        for a, b in zip(known, known[1:]):
            if 1 < b - a and (b - a) * step <= DASH_GAP_NM:
                values[a:b + 1] = np.interp(table.x[a:b + 1], table.x[[a, b]],
                                            values[[a, b]])

    return table


def outline_chart(name: str, columns: list[str]) -> Table:
    """A CC sheet: dashed curves drawn as filled outlines, 400-700 nm.

    A grid line crosses a dash at its upper and lower edge; `resample`
    averages the two, which is the middle of the stroke.
    """
    page = sheet(name)
    figure = Figure(
        page,
        x=label_axis(page, [str(w) for w in range(400, 701, 20)], False),
        y=label_axis(page, [f"{d / 10:.1f}" for d in range(11)], True),
    )

    indices = [
        index
        for index, drawing in enumerate(page.drawings)
        if drawing["type"] == "f" and len(drawing["items"]) >= OUTLINE_ITEMS
    ]
    if len(indices) != len(columns):
        raise ValueError(f"{name}: {len(indices)} curves for {columns}")

    # Sampled finer than the 2 nm of the CSV so that no dot of a dotted
    # line falls between two samples. A steep stroke is cut over more
    # than its width: the crossing check is loosened for it.
    fine = bridge(figure.resample(
        {c: figure.curve(i) for c, i in zip(columns, indices)},
        step=SAMPLE_NM, tolerance=0.03,
    ))

    keep = np.isclose(fine.x % 2, 0)
    table = Table(fine.x[keep], {c: v[keep] for c, v in fine.columns.items()})

    figure.overlay(QA / f"{name}.png", table)
    return table


def main() -> None:
    # ----------------------------------------------------------------
    # UV absorbers and the tungsten → daylight conversion filter
    # ----------------------------------------------------------------

    table = scatter("Basic-Color-Filters-W2-2B.pdf", (300, 900), "density")
    write_csv(OUT / "filter_wratten_2b.csv", "wavelength_nm", table)

    table = scatter("Basic-Color-Filters-W2-2E.pdf", (300, 900), "density")
    write_csv(OUT / "filter_wratten_2e.csv", "wavelength_nm", table)

    # 80B, 80C and 80D are dashed fills on this sheet: not read
    table = scatter("Color-Conversion-Filters-W2-80-series.pdf", (400, 700),
                    "density", count=1)
    write_csv(OUT / "filter_wratten_80a.csv", "wavelength_nm", table)

    # ----------------------------------------------------------------
    # Neutral density No. 96: one sheet per density
    # ----------------------------------------------------------------

    table = None
    for density in ("0-3", "0-6", "0-9"):
        one = scatter(f"Neutral-Density-No-96-Filters-W96-{density}ND.pdf",
                      (300, 900), f"nd_{density.replace('-', '_')}")
        table = one if table is None else table.merged(one)
    write_csv(OUT / "filter_wratten_96_nd.csv", "wavelength_nm", table)

    # ----------------------------------------------------------------
    # Daylight → tungsten conversion (85) and light balancing (81)
    # ----------------------------------------------------------------

    table = line_chart(
        "Color-Conversion-Filters-85-Series-Spectral-Transmittance.pdf",
        ["w85", "w85b", "w85c", "w85n3", "w85n6", "w85n9"],
        step=10, top=3.0,
    )
    write_csv(OUT / "filter_wratten_85_series.csv", "wavelength_nm", table)

    table = line_chart(
        "Light-Balancing-Filters-81-Series-Spectral-Transmittance.pdf",
        ["w81", "w81a", "w81b", "w81c", "w81d", "w81ef"],
        step=2, top=0.6,
    )
    write_csv(OUT / "filter_wratten_81_series.csv", "wavelength_nm", table)

    # ----------------------------------------------------------------
    # Colour compensating filters: seven strengths per colour
    # ----------------------------------------------------------------

    strengths = ["025", "05", "10", "20", "30", "40", "50"]
    for colour in ("Cyan", "Magenta", "Yellow"):
        letter = colour[0].lower()
        table = outline_chart(
            f"Color-Compensating-Filters-{colour}-Series-"
            "Spectral-Transmittance.pdf",
            [f"cc{strength}{letter}" for strength in strengths],
        )
        write_csv(OUT / f"filter_wratten_cc_{colour.lower()}.csv",
                  "wavelength_nm", table)


if __name__ == "__main__":
    main()
