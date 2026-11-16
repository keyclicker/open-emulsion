"""Fujicolor Negative Film F-64D, 8522 / 8622.

Characteristic curves: FUJIFILM MOTION PICTURE FILM MANUAL, Ref. No.
KB-1101E (2011-02), p. 33 (PDF page 18), vector, text labels.
Other figures: the one-page curve sheet `F-64D_curve.pdf` (2005),
vector, text labels.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report

ID = "fuji_f64d_8522"
MANUAL = source("fuji_motion_picture_film_manual_2011.pdf")
SHEET = source("fuji_f_64d_curve.pdf")


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves (manual): log H (lux-seconds) vs Status M
    # density. The axis is labeled in bar notation: "4.0" under a bar
    # is -4.0, "4.5" under a bar is -3.5, and so on up to 0.5.
    # ----------------------------------------------------------------

    fig = Figure(
        Page(MANUAL, 17),
        x=fit_axis([(265.13, -4.0), (284.43, -3.5), (303.72, -3.0),
                    (323.02, -2.5), (342.32, -2.0), (361.61, -1.5),
                    (380.91, -1.0), (400.21, -0.5), (419.51, 0.0),
                    (438.87, 0.5)], name="curves.x"),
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
    # (log)", 0..3. The red path ends in a 0.1 pt hook at 668 nm,
    # which is cut off.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(345.12, 400), (378.69, 450), (411.29, 500),
                    (444.86, 550), (477.46, 600), (511.03, 650),
                    (543.63, 700)], name="sensitivity.x"),
        y=fit_axis([(505.02, 0.0), (461.19, 1.0), (418.39, 2.0),
                    (375.06, 3.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": fig.curve(30, clip_x=(550, 667.9)), "g": fig.curve(29),
         "b": fig.curve(28)},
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
        x=fit_axis([(51.62, 400), (112.32, 500), (173.60, 600),
                    (234.87, 700)], name="dye_density.x"),
        y=fit_axis([(298.88, 0.0), (239.01, 0.5), (179.25, 1.0),
                    (119.52, 1.5), (59.88, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": fig.curve(26), "midscale": fig.curve(25)},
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
        x=fit_axis([(51.60, 1), (82.23, 2), (119.96, 5), (150.60, 10),
                    (178.36, 20), (195.97, 30), (208.64, 40),
                    (218.83, 50), (249.11, 100)], log=True, name="mtf.x"),
        y=fit_axis([(381.39, 100), (386.38, 90), (392.88, 80),
                    (397.94, 70), (404.36, 60), (413.14, 50),
                    (422.19, 40), (434.96, 30), (452.91, 20),
                    (482.33, 10)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(27)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
