"""Fujicolor 100, Japanese data sheet 013AR0317A (2007-08).

All four figures are vector art on page 5. Text in the figures is
outlined, so tick values are read from the rendered page and tied to
the grid lines.
"""

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_fujicolor_100"
PDF = source("013ar0317a_fujicolor_100_jp.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 4)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(89.95, -3.5), (111.49, -3.0), (133.38, -2.5),
                    (155.54, -2.0), (176.85, -1.5), (198.74, -1.0),
                    (220.34, -0.5), (242.22, 0.0), (263.82, 0.5),
                    (285.70, 1.0)]),
        y=Axis.fit([(387.59, 0.0), (366.39, 0.5), (344.96, 1.0),
                    (322.83, 1.5), (301.21, 2.0), (279.65, 2.5),
                    (257.81, 3.0), (235.73, 3.5), (214.57, 4.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve((10, 0)),
            "g": fig.curve((10, 2)),
            "b": fig.curve((10, 1)),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: relative log scale, only a 1.0 interval is
    # printed. 0.0 = lower line of that bracket, 1.0 = upper line.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(348.31, 400), (405.56, 500), (462.81, 600),
                    (519.77, 700)]),
        y=Axis.fit([(329.51, 0.0), (272.32, 1.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve((16, 2)),
            "g": fig.curve((16, 1)),
            "b": fig.curve((16, 0)),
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
        x=Axis.fit([(337.46, 400), (397.80, 500), (458.20, 600),
                    (519.79, 700)]),
        y=Axis.fit([(634.32, 0.0), (604.61, 0.5), (575.23, 1.0),
                    (544.92, 1.5), (515.77, 2.0)]),
    )
    table = fig.resample(
        {"dmin": fig.curve((25, 1)), "midscale": fig.curve((25, 0))},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%), one curve
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(94.22, 1), (149.85, 5), (172.75, 10), (195.00, 20),
                    (224.07, 50), (247.46, 100), (271.54, 200)],
                   log=True, tolerance=HAND_DRAWN),
        y=Axis.fit([(486.67, 150), (499.93, 100), (512.45, 70), (523.31, 50),
                    (540.83, 30), (554.72, 20), (577.99, 10), (591.18, 7),
                    (602.37, 5), (620.29, 3), (634.41, 2)],
                   log=True, tolerance=HAND_DRAWN),
    )
    table = fig.resample({"all": fig.curve(21)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
