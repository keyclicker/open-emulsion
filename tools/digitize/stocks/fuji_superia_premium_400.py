"""Fujicolor Superia Premium 400, Japanese data sheet 013AR0324A (2009-03).

All four figures are vector art on page 5. Text in the figures is
outlined, so tick values are read from the rendered page and tied to
the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_superia_premium_400"
PDF = source("013ar0324a_superia_premium_400_jp.pdf")


def main() -> None:
    page = Page(PDF, 4)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(88.35, -4.0), (109.89, -3.5), (131.78, -3.0),
                    (153.95, -2.5), (175.26, -2.0), (197.15, -1.5),
                    (218.75, -1.0), (240.63, -0.5), (262.23, 0.0),
                    (284.11, 0.5)],
                   name="curves.x"),
        y=fit_axis([(398.58, 0.0), (377.37, 0.5), (355.95, 1.0),
                    (333.82, 1.5), (312.19, 2.0), (290.64, 2.5),
                    (268.80, 3.0), (246.71, 3.5), (225.55, 4.0)],
                   name="curves.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 10, 0), "g": subpath(fig, 10, 2),
         "b": subpath(fig, 10, 1)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    # ----------------------------------------------------------------
    # Spectral sensitivity: relative log scale, only a 1.0 interval is
    # printed. 0.0 = lower line of that bracket, 1.0 = upper line.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(350.08, 400), (407.61, 500), (464.56, 600),
                    (521.51, 700)],
                   name="sensitivity.x"),
        y=fit_axis([(339.41, 0.0), (282.22, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 17, 2), "g": subpath(fig, 17, 1),
         "b": subpath(fig, 17, 0)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)
    report(table, "sensitivity")

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(344.45, 400), (404.80, 500), (465.20, 600),
                    (526.80, 700)],
                   name="dye_density.x"),
        y=fit_axis([(654.23, 0.0), (624.53, 0.5), (595.16, 1.0),
                    (564.85, 1.5), (535.71, 2.0)],
                   name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": subpath(fig, 27, 1),
         "midscale": subpath(fig, 27, 0)},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)
    report(table, "dye_density")

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%), one curve
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(96.28, 1), (151.90, 5), (174.80, 10), (197.05, 20),
                    (226.13, 50), (249.51, 100), (273.60, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(506.17, 150), (520.01, 100), (531.96, 70), (542.82, 50),
                    (560.62, 30), (574.51, 20), (597.21, 10), (610.69, 7),
                    (621.88, 5), (639.80, 3), (653.92, 2)],
                   log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(23)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
