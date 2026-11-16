"""Fujicolor Negative Film ETERNA 400, 8583 / 8683.

Characteristic curves: FUJIFILM MOTION PICTURE FILM MANUAL, Ref. No.
KB-1101E (2011-02), p. 21 (PDF page 12), vector, text labels.
Other figures: the one-page curve sheet `ETERNA400_curve.pdf` (2005),
vector, outlined text read from the rendered page.
"""

import math

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report

ID = "fuji_eterna_400t_8583"
MANUAL = source("fuji_motion_picture_film_manual_2011.pdf")
SHEET = source("fuji_eterna400_curve.pdf")

# The exposure axis is printed in camera stops
STOP = math.log10(2.0)


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves (manual): camera stops (-6..6) vs Status M
    # density. Written as relative log exposure, 0 = camera stop 0.0.
    # ----------------------------------------------------------------

    fig = Figure(
        Page(MANUAL, 11),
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
        {"r": fig.curve(7), "g": fig.curve(6), "b": fig.curve(5)},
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
        x=fit_axis([(342.55, 400), (373.66, 450), (404.78, 500),
                    (435.89, 550), (467.01, 600), (498.12, 650),
                    (529.24, 700)], name="sensitivity.x"),
        y=fit_axis([(529.80, 0.0), (490.63, 1.0), (451.46, 2.0),
                    (412.29, 3.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": fig.curve(1628), "g": fig.curve(1627), "b": fig.curve(1626)},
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
        x=fit_axis([(69.69, 400), (126.08, 500), (182.46, 600),
                    (238.85, 700)], name="dye_density.x"),
        y=fit_axis([(322.93, 0.0), (268.35, 0.5), (213.77, 1.0),
                    (159.19, 1.5), (104.61, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": fig.curve(1624), "midscale": fig.curve(1623)},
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
        x=fit_axis([(69.57, 1), (95.72, 2), (129.14, 5), (154.38, 10),
                    (179.17, 20), (193.95, 30), (204.63, 40),
                    (213.50, 50), (238.97, 100)], log=True, name="mtf.x"),
        y=fit_axis([(417.24, 100), (421.57, 90), (427.25, 80),
                    (431.80, 70), (437.03, 60), (445.21, 50),
                    (452.95, 40), (463.86, 30), (479.10, 20),
                    (504.11, 10)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(1625)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
