"""Fujicolor Pro 400H Professional, data sheet AF3-176E (2005-01).

All four figures are vector art on page 8. Text is outlined, so tick
values are read from the rendered page and tied to the grid lines.
"""

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_pro_400h"
PDF = source("af3-176e_pro_400h.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 7)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(78.63, -4.0), (99.00, -3.5), (120.35, -3.0),
                    (141.41, -2.5), (161.91, -2.0), (182.41, -1.5),
                    (203.19, -1.0), (223.69, -0.5), (244.47, 0.0),
                    (264.75, 0.5), (285.52, 1.0)]),
        y=Axis.fit([(249.57, 0.0), (228.73, 0.5), (208.24, 1.0),
                    (187.46, 1.5), (166.67, 2.0), (146.46, 2.5),
                    (125.40, 3.0), (105.04, 3.5)]),
    )
    table = fig.resample(
        {
            "r": fig.curve((66, 2)),
            "g": fig.curve((66, 1)),
            "b": fig.curve((66, 0)),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: relative log scale, only a 1.0 interval is
    # printed. 0.0 = lower line of that bracket, 1.0 = upper line.
    # The dashed curve is the 4th (cyan-sensitive) layer.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(346.87, 400), (399.32, 500), (451.96, 600),
                    (504.48, 700)]),
        y=Axis.fit([(206.96, 0.0), (155.83, 1.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve((365, 2)),
            "g": fig.curve((365, 1)),
            "b": fig.curve((365, 0)),
            "c4": fig.curve(366),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(334.86, 400), (397.23, 500), (459.76, 600),
                    (522.71, 700)]),
        y=Axis.fit([(538.69, 0.0), (502.17, 0.5), (462.58, 1.0),
                    (424.04, 1.5), (386.04, 2.0)], tolerance=HAND_DRAWN),
    )
    table = fig.resample(
        {"dmin": fig.curve((624, 1)), "midscale": fig.curve((624, 0))},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%), one curve
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(85.80, 1), (149.31, 5), (173.96, 10), (199.11, 20),
                    (230.32, 50), (256.04, 100), (283.91, 200)],
                   log=True, tolerance=HAND_DRAWN),
        y=Axis.fit([(374.29, 150), (389.70, 100), (403.54, 70),
                    (415.82, 50), (435.31, 30), (451.58, 20),
                    (477.22, 10), (490.51, 7), (503.68, 5),
                    (523.29, 3), (538.91, 2)], log=True),
    )
    table = fig.resample({"all": fig.curve(471)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
