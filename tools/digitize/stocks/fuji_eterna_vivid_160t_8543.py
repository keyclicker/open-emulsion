"""Fujicolor Negative Film ETERNA Vivid 160, 8543 / 8643, KB-0701E (2007-03).

All four figures are vector art on page 1 of the brochure. The page
carries /Rotate 90, so the recipe works on a derotated copy. Tick
values come from the text labels next to the grid lines.
"""

import math

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import derotated, fit_axis, report

ID = "fuji_eterna_vivid_160t_8543"
PDF = source("fuji_kb-0701e_eterna_vivid160.pdf")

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
        x=fit_axis([(345.94, -6 * STOP), (360.95, -5 * STOP),
                    (375.96, -4 * STOP), (390.97, -3 * STOP),
                    (405.98, -2 * STOP), (420.99, -1 * STOP),
                    (436.00, 0 * STOP), (451.02, 1 * STOP),
                    (466.03, 2 * STOP), (481.04, 3 * STOP),
                    (496.05, 4 * STOP), (511.06, 5 * STOP),
                    (526.07, 6 * STOP)], name="curves.x"),
        y=fit_axis([(254.44, 0.0), (229.30, 0.5), (204.13, 1.0),
                    (178.98, 1.5), (153.82, 2.0), (128.66, 2.5),
                    (103.50, 3.0)], name="curves.y"),
    )
    table = fig.resample(
        {"r": fig.curve(66), "g": fig.curve(65), "b": fig.curve(64)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    # ----------------------------------------------------------------
    # Spectral sensitivity: "Relative spectral sensitivity (log)", 0..3
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(343.62, 400), (374.55, 450), (404.79, 500),
                    (435.38, 550), (466.31, 600), (497.23, 650),
                    (528.16, 700)], name="sensitivity.x"),
        y=fit_axis([(528.60, 0.0), (489.14, 1.0), (450.61, 2.0),
                    (411.39, 3.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": fig.curve(47), "g": fig.curve(48), "b": fig.curve(49)},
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
        x=fit_axis([(69.86, 400), (125.26, 500), (182.53, 600),
                    (238.86, 700)], name="dye_density.x"),
        y=fit_axis([(321.91, 0.0), (267.00, 0.5), (212.98, 1.0),
                    (158.07, 1.5), (103.60, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": fig.curve(43), "midscale": fig.curve(44)},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)
    report(table, "dye_density")

    # ----------------------------------------------------------------
    # Contrast transfer function: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(69.86, 1), (95.33, 2), (128.41, 5), (154.64, 10),
                    (179.35, 20), (194.17, 30), (205.20, 40),
                    (213.94, 50), (239.03, 100)], log=True, name="mtf.x"),
        y=fit_axis([(415.45, 100), (420.14, 90), (425.21, 80),
                    (429.89, 70), (435.35, 60), (442.77, 50),
                    (451.35, 40), (462.27, 30), (477.88, 20),
                    (503.24, 10)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(58)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
