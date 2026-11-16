"""Fujicolor Negative Film ETERNA Vivid 500, 8547 / 8647, KB-0901E (2009-04).

All four figures are vector art on page 1 of the brochure, with every
stroke converted to a filled outline: grid lines are thin rectangles
(their centres are the ticks), curves are polygons around the line,
the dotted minimum-density curve is one polygon per dot. The page
carries /Rotate 90: coordinates are those of the upright page.
"""

import math

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_eterna_vivid_500t_8547"
PDF = source("fuji_kb-0901e_eterna_vivid500.pdf")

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
        x=Axis.fit([(370.88, -6 * STOP), (384.39, -5 * STOP),
                    (397.90, -4 * STOP), (411.41, -3 * STOP),
                    (424.92, -2 * STOP), (438.43, -1 * STOP),
                    (451.94, 0 * STOP), (465.45, 1 * STOP),
                    (478.96, 2 * STOP), (492.47, 3 * STOP),
                    (505.98, 4 * STOP), (519.49, 5 * STOP),
                    (533.00, 6 * STOP)]),
        y=Axis.fit([(271.05, 0.0), (248.44, 0.5), (225.80, 1.0),
                    (203.16, 1.5), (180.52, 2.0), (157.88, 2.5),
                    (135.23, 3.0)]),
    )
    table = fig.resample(
        {
            "r": fig.outlined_curve(93),
            "g": fig.outlined_curve(95),
            "b": fig.outlined_curve(94),
        },
        step=0.02, spread=0.05,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: "Relative spectral sensitivity (log)", 0..3
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(368.15, 400), (396.10, 450), (424.04, 500),
                    (451.97, 550), (479.92, 600), (507.86, 650),
                    (535.80, 700)]),
        y=Axis.fit([(517.82, 0.0), (482.66, 1.0), (447.49, 2.0),
                    (412.33, 3.0)]),
    )
    table = fig.resample(
        {
            "r": fig.outlined_curve(89),
            "g": fig.outlined_curve(88),
            "b": fig.outlined_curve(87),
        },
        step=2, spread=0.5,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral density: only D-min (dotted) and midscale neutral
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(122.42, 400), (173.12, 500), (223.82, 600),
                    (274.52, 700)]),
        y=Axis.fit([(331.80, 0.0), (282.68, 0.5), (233.56, 1.0),
                    (184.44, 1.5), (135.32, 2.0)]),
    )
    table = fig.resample(
        {"dmin": fig.dotted_curve(92), "midscale": fig.outlined_curve(91)},
        step=2, spread=0.2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # Contrast transfer function: log-log, cycles/mm vs response.
    # Printed as a fraction (1.0 = zero frequency); written in percent.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(122.43, 1), (145.93, 2), (175.96, 5), (198.65, 10),
                    (220.93, 20), (234.21, 30), (243.82, 40),
                    (251.79, 50), (274.68, 100)], log=True),
        y=Axis.fit([(416.75, 100), (420.65, 90), (425.77, 80),
                    (429.87, 70), (434.58, 60), (441.95, 50),
                    (448.92, 40), (458.75, 30), (472.48, 20),
                    (495.01, 10)], log=True, tolerance=HAND_DRAWN),
    )
    table = fig.resample({"all": fig.outlined_curve(73)}, per_decade=20,
                         spread=0.05)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
