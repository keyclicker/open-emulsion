"""Fujicolor Negative Film ETERNA 250D, 8563 / 8663, KB-0507ER (2007-05).

All four figures are vector art on page 1 of the brochure. The page
carries /Rotate 90: coordinates are those of the upright page. Text
is outlined: tick values are read from the rendered page and tied to
the grid lines.
"""

import math

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_eterna_250d_8563"
PDF = source("fuji_eterna250d_brochure_2007.pdf")

# The exposure axis is printed in camera stops
STOP = math.log10(2.0)


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 0)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: camera stops (-6..6) vs Status M density.
    # Written as relative log exposure, 0 = camera stop 0.0.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(379.38, -6 * STOP), (392.59, -5 * STOP),
                    (405.81, -4 * STOP), (419.02, -3 * STOP),
                    (432.24, -2 * STOP), (445.45, -1 * STOP),
                    (458.67, 0 * STOP), (471.89, 1 * STOP),
                    (485.11, 2 * STOP), (498.32, 3 * STOP),
                    (511.54, 4 * STOP), (524.75, 5 * STOP),
                    (537.97, 6 * STOP)]),
        y=Axis.fit([(271.20, 0.0), (249.04, 0.5), (226.87, 1.0),
                    (204.69, 1.5), (182.52, 2.0), (160.35, 2.5),
                    (138.18, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(1497), "g": fig.curve(1498), "b": fig.curve(1499)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: "Relative spectral sensitivity (log)", 0..3
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(376.40, 400), (403.82, 450), (431.25, 500),
                    (458.67, 550), (486.10, 600), (513.52, 650),
                    (540.95, 700)]),
        y=Axis.fit([(512.95, 0.0), (478.42, 1.0), (443.90, 2.0),
                    (409.37, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(1493), "g": fig.curve(1492), "b": fig.curve(1491)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral density: only D-min (dotted) and midscale neutral
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(135.90, 400), (185.60, 500), (235.30, 600),
                    (285.00, 700)]),
        y=Axis.fit([(330.61, 0.0), (282.51, 0.5), (234.40, 1.0),
                    (186.29, 1.5), (138.18, 2.0)]),
    )
    table = fig.resample(
        {"dmin": fig.curve(1489), "midscale": fig.curve(1488)},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # Contrast transfer function: log-log, cycles/mm vs response.
    # Printed as a fraction (1.0 = zero frequency); written in percent.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(135.79, 1), (158.84, 2), (188.30, 5), (210.55, 10),
                    (232.39, 20), (245.42, 30), (254.84, 40),
                    (262.66, 50), (285.10, 100)], log=True),
        y=Axis.fit([(413.74, 100), (417.55, 90), (422.56, 80),
                    (426.57, 70), (431.18, 60), (438.39, 50),
                    (445.21, 40), (454.83, 30), (468.26, 20),
                    (490.30, 10)], log=True, tolerance=HAND_DRAWN),
    )
    table = fig.resample({"all": fig.curve(1490)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
