"""Fujicolor Negative Film ETERNA Vivid 500, 8547 / 8647, KB-0901E (2009-04).

All four figures are vector art on page 1 of the brochure, with every
stroke converted to a filled outline: grid lines are thin rectangles
(their centres are the ticks), curves are polygons around the line,
the dotted minimum-density curve is one polygon per dot. The page
carries /Rotate 90, so the recipe works on a derotated copy.
"""

import math

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import (derotated, dotted, fit_axis, outlined,
                                      report)

ID = "fuji_eterna_vivid_500t_8547"
PDF = source("fuji_kb-0901e_eterna_vivid500.pdf")

# The exposure axis is printed in camera stops
STOP = math.log10(2.0)


def main() -> None:
    page = Page(derotated(PDF), 0)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: camera stops (-6..6) vs Status M density.
    # Written as relative log exposure, 0 = camera stop 0.0.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(370.88, -6 * STOP), (384.39, -5 * STOP),
                    (397.90, -4 * STOP), (411.41, -3 * STOP),
                    (424.92, -2 * STOP), (438.43, -1 * STOP),
                    (451.94, 0 * STOP), (465.45, 1 * STOP),
                    (478.96, 2 * STOP), (492.47, 3 * STOP),
                    (505.98, 4 * STOP), (519.49, 5 * STOP),
                    (533.00, 6 * STOP)], name="curves.x"),
        y=fit_axis([(271.05, 0.0), (248.44, 0.5), (225.80, 1.0),
                    (203.16, 1.5), (180.52, 2.0), (157.88, 2.5),
                    (135.23, 3.0)], name="curves.y"),
    )
    table = fig.resample(
        {"r": outlined(fig, 93), "g": outlined(fig, 95),
         "b": outlined(fig, 94)},
        step=0.02, tolerance=0.05,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    # ----------------------------------------------------------------
    # Spectral sensitivity: "Relative spectral sensitivity (log)", 0..3
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(368.15, 400), (396.10, 450), (424.04, 500),
                    (451.97, 550), (479.92, 600), (507.86, 650),
                    (535.80, 700)], name="sensitivity.x"),
        y=fit_axis([(517.82, 0.0), (482.66, 1.0), (447.49, 2.0),
                    (412.33, 3.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": outlined(fig, 89), "g": outlined(fig, 88),
         "b": outlined(fig, 87)},
        step=2, tolerance=0.5,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)
    report(table, "sensitivity")

    # ----------------------------------------------------------------
    # Spectral density: only D-min (dotted) and midscale neutral
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(122.42, 400), (173.12, 500), (223.82, 600),
                    (274.52, 700)], name="dye_density.x"),
        y=fit_axis([(331.80, 0.0), (282.68, 0.5), (233.56, 1.0),
                    (184.44, 1.5), (135.32, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": dotted(fig, 92), "midscale": outlined(fig, 91)},
        step=2, tolerance=0.2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)
    report(table, "dye_density")

    # ----------------------------------------------------------------
    # Contrast transfer function: log-log, cycles/mm vs response.
    # Printed as a fraction (1.0 = zero frequency); written in percent.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(122.43, 1), (145.93, 2), (175.96, 5), (198.65, 10),
                    (220.93, 20), (234.21, 30), (243.82, 40),
                    (251.79, 50), (274.68, 100)], log=True, name="mtf.x"),
        y=fit_axis([(416.75, 100), (420.65, 90), (425.77, 80),
                    (429.87, 70), (434.58, 60), (441.95, 50),
                    (448.92, 40), (458.75, 30), (472.48, 20),
                    (495.01, 10)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": outlined(fig, 73)}, per_decade=20,
                         tolerance=0.05)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
