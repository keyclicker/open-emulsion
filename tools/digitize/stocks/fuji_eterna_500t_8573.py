"""Fujicolor Negative Film ETERNA 500, 8573 / 8673, KB-501E (2005-01).

All four figures are vector art on page 3 of the brochure. Text is
outlined, so tick values are read from the rendered page and tied to
the grid lines.
"""

import math

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report

ID = "fuji_eterna_500t_8573"
PDF = source("fuji_eterna500.pdf")

# The exposure axis is printed in camera stops
STOP = math.log10(2.0)


def main() -> None:
    page = Page(PDF, 2)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: camera stops (-6..6) vs Status M density.
    # Written as relative log exposure, 0 = camera stop 0.0.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(346.79, -6 * STOP), (361.79, -5 * STOP),
                    (376.78, -4 * STOP), (391.78, -3 * STOP),
                    (406.77, -2 * STOP), (421.76, -1 * STOP),
                    (436.76, 0 * STOP), (451.75, 1 * STOP),
                    (466.75, 2 * STOP), (481.74, 3 * STOP),
                    (496.74, 4 * STOP), (511.73, 5 * STOP),
                    (526.73, 6 * STOP)], name="curves.x"),
        y=fit_axis([(254.04, 0.0), (228.90, 0.5), (203.74, 1.0),
                    (178.59, 1.5), (153.43, 2.0), (128.28, 2.5),
                    (103.13, 3.0)], name="curves.y"),
    )
    table = fig.resample(
        {"r": fig.curve(1274), "g": fig.curve(1273), "b": fig.curve(1272)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    # ----------------------------------------------------------------
    # Spectral sensitivity: "Relative Spectral Sensitivity (log)", 0..3
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(343.42, 400), (374.53, 450), (405.64, 500),
                    (436.76, 550), (467.88, 600), (498.99, 650),
                    (530.10, 700)], name="sensitivity.x"),
        y=fit_axis([(528.32, 0.0), (489.15, 1.0), (449.98, 2.0),
                    (410.81, 3.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": fig.curve(1238), "g": fig.curve(1237), "b": fig.curve(1236)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)
    report(table, "sensitivity")

    # ----------------------------------------------------------------
    # Spectral density: only D-min (dotted) and midscale neutral
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(70.56, 400), (126.94, 500), (183.33, 600),
                    (239.72, 700)], name="dye_density.x"),
        y=fit_axis([(321.45, 0.0), (266.87, 0.5), (212.29, 1.0),
                    (157.71, 1.5), (103.13, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": fig.curve(1460), "midscale": fig.curve(1459)},
        step=2,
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
        x=fit_axis([(70.44, 1), (96.58, 2), (130.01, 5), (155.25, 10),
                    (180.04, 20), (194.82, 30), (205.50, 40),
                    (214.37, 50), (239.83, 100)], log=True, name="mtf.x"),
        y=fit_axis([(415.76, 100), (420.09, 90), (425.77, 80),
                    (430.32, 70), (435.55, 60), (443.73, 50),
                    (451.46, 40), (462.38, 30), (477.61, 20),
                    (502.63, 10)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(889)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
