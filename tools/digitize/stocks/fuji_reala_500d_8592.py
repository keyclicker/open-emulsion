"""Fujicolor Negative Film REALA 500D, 8592 / 8692.

Characteristic curves: FUJIFILM MOTION PICTURE FILM MANUAL, Ref. No.
KB-1101E (2011-02), p. 45 (PDF page 24), vector, text labels.
Other figures: the one-page curve sheet `Reala500D_curve.pdf` (2005),
vector, outlined text read from the rendered page.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report

ID = "fuji_reala_500d_8592"
MANUAL = source("fuji_motion_picture_film_manual_2011.pdf")
SHEET = source("fuji_reala500d_curve.pdf")


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves (manual): log H (lux-seconds) vs Status M
    # density. The axis is labeled in bar notation: "4.0" under a bar
    # is -4.0, "4.5" under a bar is -3.5, and so on up to 0.5.
    # ----------------------------------------------------------------

    fig = Figure(
        Page(MANUAL, 23),
        x=fit_axis([(265.02, -4.0), (284.32, -3.5), (303.61, -3.0),
                    (322.91, -2.5), (342.21, -2.0), (361.51, -1.5),
                    (380.80, -1.0), (400.10, -0.5), (419.40, 0.0),
                    (438.76, 0.5)], name="curves.x"),
        y=fit_axis([(207.69, 0.0), (186.89, 0.5), (166.09, 1.0),
                    (145.29, 1.5), (124.49, 2.0), (103.69, 2.5),
                    (82.89, 3.0)], name="curves.y"),
    )
    table = fig.resample(
        {"r": fig.curve(5), "g": fig.curve(4), "b": fig.curve(3)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    page = Page(SHEET, 0)

    # ----------------------------------------------------------------
    # Spectral sensitivity (sheet): "Relative Spectral Sensitivity
    # (log)", 0..3. The dotted curve "C" is the 4th colour layer.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(342.27, 400), (375.93, 450), (411.06, 500),
                    (444.40, 550), (478.82, 600), (512.86, 650),
                    (546.91, 700)], name="sensitivity.x"),
        y=fit_axis([(512.81, 0.0), (469.69, 1.0), (426.19, 2.0),
                    (382.69, 3.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": fig.curve(976), "g": fig.curve(975), "b": fig.curve(974),
         "c4": fig.curve(977)},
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
        x=fit_axis([(51.68, 400), (114.13, 500), (175.32, 600),
                    (235.86, 700)], name="dye_density.x"),
        y=fit_axis([(306.94, 0.0), (247.03, 0.5), (187.12, 1.0),
                    (127.21, 1.5), (67.30, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": fig.curve(941), "midscale": fig.curve(940)},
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
        x=fit_axis([(51.63, 1), (83.44, 2), (120.85, 5), (153.68, 10),
                    (180.63, 20), (197.86, 30), (211.12, 40),
                    (221.72, 50), (251.32, 100)], log=True, name="mtf.x"),
        y=fit_axis([(388.88, 100), (394.62, 90), (401.25, 80),
                    (405.67, 70), (411.85, 60), (421.13, 50),
                    (429.97, 40), (442.34, 30), (460.89, 20),
                    (490.05, 10)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(970)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
