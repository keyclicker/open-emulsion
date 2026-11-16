"""Fujicolor C200, data sheet AF3-0249E (2017-05).

Page 6 carries its four figures as 600 dpi black-and-white bitmaps,
not vector art: each figure is rendered at 600 dpi, grid lines give
the ticks in pixels, and the curves are followed along their strokes
from a seed pixel on each.
"""

from digitize import (Axis, Page, RasterFigure, qa_dir, source, stock_dir,
                      write_csv)

from stocks._helpers_fuji_neg import (fit_axis, follow_stroke, raster_overlay,
                                      report, stroke_mask)

ID = "fuji_c200"
PDF = source("af3-0249e_c200.pdf")

DPI = 600
# Curve strokes are 8-10 px thick, grid lines 3 px
MIN_STROKE = 6


def main() -> None:
    page = Page(PDF, 5)
    out, qa = stock_dir(ID), qa_dir(ID)

    def figure(clip, x: Axis, y: Axis) -> RasterFigure:
        """One figure of the page, rendered at the bitmap's resolution."""
        return RasterFigure(page.render(clip, zoom=DPI / 72), x, y)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = figure(
        (57.6, 114.0, 278.64, 313.32),
        x=fit_axis([(211.0, -4.0), (389.5, -3.5), (572.0, -3.0),
                    (755.5, -2.5), (932.0, -2.0), (1113.0, -1.5),
                    (1293.0, -1.0), (1474.5, -0.5), (1653.5, 0.0),
                    (1836.5, 0.5)], name="curves.x"),
        y=fit_axis([(1468.0, 0.0), (1292.5, 0.5), (1114.0, 1.0),
                    (930.5, 1.5), (751.0, 2.0), (572.0, 2.5),
                    (391.0, 3.0), (208.0, 3.5), (32.5, 4.0)],
                   name="curves.y"),
    )
    mask, box = stroke_mask(fig.image, MIN_STROKE), (216, 40, 1832, 1462)
    table = fig.resample(
        {"r": follow_stroke(mask, (420, 1417), box),
         "g": follow_stroke(mask, (420, 1314.5), box),
         "b": follow_stroke(mask, (420, 1205), box)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    raster_overlay(fig, qa / "curves.png", table)
    report(table, "curves")

    # ----------------------------------------------------------------
    # Spectral sensitivity: relative log scale, only a 1.0 interval is
    # printed. 0.0 = lower line of that bracket, 1.0 = upper line.
    # ----------------------------------------------------------------

    fig = figure(
        (306.9, 112.9, 528.2, 286.0),
        x=fit_axis([(301.0, 400), (784.0, 500), (1262.0, 600),
                    (1740.0, 700)], name="sensitivity.x"),
        y=fit_axis([(962.0, 0.0), (481.5, 1.0)], name="sensitivity.y"),
    )
    mask, box = stroke_mask(fig.image, MIN_STROKE), (210, 8, 1834, 1432)
    table = fig.resample(
        {"r": follow_stroke(mask, (1400, 361.5), box),
         "g": follow_stroke(mask, (1000, 295), box),
         "b": follow_stroke(mask, (450, 299), box)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    raster_overlay(fig, qa / "sensitivity.png", table)
    report(table, "sensitivity")

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = figure(
        (307.32, 391.08, 538.32, 563.76),
        x=fit_axis([(305.5, 400), (808.5, 500), (1311.0, 600),
                    (1824.5, 700)], name="dye_density.x"),
        y=fit_axis([(1237.0, 0.0), (989.5, 0.5), (745.0, 1.0),
                    (493.0, 1.5), (250.5, 2.0)], name="dye_density.y"),
    )
    mask, box = stroke_mask(fig.image, MIN_STROKE), (214, 6, 1915, 1232)
    table = fig.resample(
        {"dmin": follow_stroke(mask, (600, 811), box),
         "midscale": follow_stroke(mask, (600, 283), box)},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    raster_overlay(fig, qa / "dye_density.png", table)
    report(table, "dye_density")

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%), one curve
    # ----------------------------------------------------------------

    fig = figure(
        (59.64, 388.92, 266.64, 563.52),
        x=fit_axis([(187.5, 1), (651.0, 5), (842.0, 10), (1027.0, 20),
                    (1269.5, 50), (1464.0, 100), (1665.0, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(37.5, 150), (153.0, 100), (252.0, 70), (343.0, 50),
                    (491.0, 30), (607.0, 20), (795.0, 10), (907.5, 7),
                    (1001.0, 5), (1150.0, 3), (1268.0, 2)],
                   log=True, name="mtf.y"),
    )
    mask, box = stroke_mask(fig.image, MIN_STROKE), (193, 44, 1660, 1262)
    table = fig.resample({"all": follow_stroke(mask, (600, 104.5), box)},
                         per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    raster_overlay(fig, qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
