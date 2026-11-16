"""Fujicolor Negative Film ETERNA 250, 8553 / 8653.

Characteristic curves: FUJIFILM MOTION PICTURE FILM MANUAL, Ref. No.
KB-1101E (2011-02), p. 17 (PDF page 10), vector, text labels.
Other figures: the one-page curve sheet `ETERNA250_curve.pdf` (2005),
vector, text labels.
"""

import math

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report

ID = "fuji_eterna_250t_8553"
MANUAL = source("fuji_motion_picture_film_manual_2011.pdf")
SHEET = source("fuji_eterna250_curve.pdf")

# The manual prints the exposure axis in camera stops
STOP = math.log10(2.0)


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves (manual): camera stops (-6..6) vs Status M
    # density. Written as relative log exposure, 0 = camera stop 0.0.
    # ----------------------------------------------------------------

    fig = Figure(
        Page(MANUAL, 9),
        x=fit_axis([(277.54, -6 * STOP), (289.95, -5 * STOP),
                    (302.36, -4 * STOP), (314.77, -3 * STOP),
                    (327.18, -2 * STOP), (339.59, -1 * STOP),
                    (352.01, 0 * STOP), (364.42, 1 * STOP),
                    (376.83, 2 * STOP), (389.24, 3 * STOP),
                    (401.65, 4 * STOP), (414.06, 5 * STOP),
                    (426.47, 6 * STOP)], name="curves.x"),
        y=fit_axis([(207.63, 0.0), (186.84, 0.5), (166.04, 1.0),
                    (145.24, 1.5), (124.43, 2.0), (103.63, 2.5),
                    (82.84, 3.0)], name="curves.y"),
    )
    table = fig.resample(
        {"r": fig.curve(5), "g": fig.curve(6), "b": fig.curve(7)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    page = Page(SHEET, 0)

    # ----------------------------------------------------------------
    # Spectral sensitivity (sheet): "Relative Spectral Sensitivity
    # (log)", 0..3
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(344.44, 400), (378.01, 450), (410.61, 500),
                    (444.18, 550), (476.78, 600), (510.35, 650),
                    (542.95, 700)], name="sensitivity.x"),
        y=fit_axis([(504.60, 0.0), (460.77, 1.0), (417.97, 2.0),
                    (374.64, 3.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": fig.curve(31), "g": fig.curve(30), "b": fig.curve(29)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)
    report(table, "sensitivity")

    # ----------------------------------------------------------------
    # Spectral density (sheet): only D-min (dotted) and midscale
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(50.95, 400), (111.64, 500), (172.93, 600),
                    (234.20, 700)], name="dye_density.x"),
        y=fit_axis([(298.46, 0.0), (238.59, 0.5), (178.83, 1.0),
                    (119.10, 1.5), (59.46, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": fig.curve(33), "midscale": fig.curve(32)},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)
    report(table, "dye_density")

    # ----------------------------------------------------------------
    # Contrast transfer function (sheet): log-log, cycles/mm vs
    # response. Printed as a fraction; written in percent.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(50.92, 1), (81.55, 2), (119.28, 5), (149.93, 10),
                    (177.68, 20), (195.29, 30), (207.96, 40),
                    (218.16, 50), (248.44, 100)], log=True, name="mtf.x"),
        y=fit_axis([(380.97, 100), (385.96, 90), (392.46, 80),
                    (397.52, 70), (403.94, 60), (412.72, 50),
                    (421.77, 40), (434.54, 30), (452.48, 20),
                    (481.91, 10)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(34)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
