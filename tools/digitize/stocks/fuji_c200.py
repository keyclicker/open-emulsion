"""Fujicolor C200, data sheet AF3-0249E (2017-05).

Page 6 carries its four figures as 600 dpi black-and-white bitmaps,
not vector art: each figure is rendered at 600 dpi, grid lines give
the ticks in pixels, and the curves are followed along their strokes
from a seed pixel on each.
"""

from digitize import (HAND_DRAWN, Axis, Page, RasterFigure, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_c200"
PDF = source("af3-0249e_c200.pdf")

DPI = 600
# Curve strokes are 8-10 px thick, grid lines 3 px
MIN_STROKE = 6


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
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
        x=Axis.fit([(211.0, -4.0), (389.5, -3.5), (572.0, -3.0),
                    (755.5, -2.5), (932.0, -2.0), (1113.0, -1.5),
                    (1293.0, -1.0), (1474.5, -0.5), (1653.5, 0.0),
                    (1836.5, 0.5)]),
        y=Axis.fit([(1468.0, 0.0), (1292.5, 0.5), (1114.0, 1.0),
                    (930.5, 1.5), (751.0, 2.0), (572.0, 2.5),
                    (391.0, 3.0), (208.0, 3.5), (32.5, 4.0)]),
    )
    box = (216, 40, 1832, 1462)
    table = fig.resample(
        {
            "r": fig.trace_stroke((420, 1417), MIN_STROKE, box),
            "g": fig.trace_stroke((420, 1314.5), MIN_STROKE, box),
            "b": fig.trace_stroke((420, 1205), MIN_STROKE, box),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: relative log scale, only a 1.0 interval is
    # printed. 0.0 = lower line of that bracket, 1.0 = upper line.
    # ----------------------------------------------------------------

    fig = figure(
        (306.9, 112.9, 528.2, 286.0),
        x=Axis.fit([(301.0, 400), (784.0, 500), (1262.0, 600),
                    (1740.0, 700)]),
        y=Axis.fit([(962.0, 0.0), (481.5, 1.0)]),
    )
    box = (210, 8, 1834, 1432)
    table = fig.resample(
        {
            "r": fig.trace_stroke((1400, 361.5), MIN_STROKE, box),
            "g": fig.trace_stroke((1000, 295), MIN_STROKE, box),
            "b": fig.trace_stroke((450, 299), MIN_STROKE, box),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = figure(
        (307.32, 391.08, 538.32, 563.76),
        x=Axis.fit([(305.5, 400), (808.5, 500), (1311.0, 600),
                    (1824.5, 700)]),
        y=Axis.fit([(1237.0, 0.0), (989.5, 0.5), (745.0, 1.0),
                    (493.0, 1.5), (250.5, 2.0)]),
    )
    box = (214, 6, 1915, 1232)
    table = fig.resample(
        {
            "dmin": fig.trace_stroke((600, 811), MIN_STROKE, box),
            "midscale": fig.trace_stroke((600, 283), MIN_STROKE, box),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%), one curve
    # ----------------------------------------------------------------

    fig = figure(
        (59.64, 388.92, 266.64, 563.52),
        x=Axis.fit([(187.5, 1), (651.0, 5), (842.0, 10), (1027.0, 20),
                    (1269.5, 50), (1464.0, 100), (1665.0, 200)],
                   log=True, tolerance=HAND_DRAWN),
        y=Axis.fit([(37.5, 150), (153.0, 100), (252.0, 70), (343.0, 50),
                    (491.0, 30), (607.0, 20), (795.0, 10), (907.5, 7),
                    (1001.0, 5), (1150.0, 3), (1268.0, 2)],
                   log=True, tolerance=HAND_DRAWN),
    )
    box = (193, 44, 1660, 1262)
    table = fig.resample(
        {"all": fig.trace_stroke((600, 104.5), MIN_STROKE, box)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
