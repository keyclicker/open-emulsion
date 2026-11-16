"""Fujicolor Superia X-TRA 400 [CH], data sheet AF3-0217E (2006-10).

All four figures are vector art on page 6. Text is outlined, so tick
values are read from the rendered page and tied to the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_superia_xtra_400"
PDF = source("af3-0217e_superia_xtra_400.pdf")


def main() -> None:
    page = Page(PDF, 5)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(85.07, -4.0), (106.60, -3.5), (128.49, -3.0),
                    (150.65, -2.5), (171.95, -2.0), (193.83, -1.5),
                    (215.42, -1.0), (237.30, -0.5), (258.89, 0.0),
                    (280.76, 0.5)], name="curves.x"),
        y=fit_axis([(277.50, 0.0), (256.30, 0.5), (234.87, 1.0),
                    (212.74, 1.5), (191.12, 2.0), (169.56, 2.5),
                    (147.72, 3.0), (125.64, 3.5), (104.47, 4.0)],
                   name="curves.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 40, 0), "g": subpath(fig, 40, 2),
         "b": subpath(fig, 40, 1)},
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
        x=fit_axis([(350.42, 400), (407.95, 500), (464.90, 600),
                    (521.85, 700)], name="sensitivity.x"),
        y=fit_axis([(219.07, 0.0), (161.86, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 48, 2), "g": subpath(fig, 48, 1),
         "b": subpath(fig, 48, 0)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)
    report(table, "sensitivity")

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given.
    # Drawing 60 holds each curve twice; the first copies are used.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(344.93, 400), (405.30, 500), (465.72, 600),
                    (527.34, 700)], name="dye_density.x"),
        y=fit_axis([(536.78, 0.0), (507.09, 0.5), (477.73, 1.0),
                    (447.44, 1.5), (418.31, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": subpath(fig, 60, 1), "midscale": subpath(fig, 60, 0)},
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
        x=fit_axis([(93.42, 1), (149.03, 5), (171.92, 10), (194.17, 20),
                    (223.24, 50), (246.62, 100), (270.70, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(389.55, 150), (403.39, 100), (415.34, 70),
                    (426.20, 50), (444.01, 30), (457.90, 20),
                    (480.61, 10), (494.09, 7), (505.28, 5),
                    (523.21, 3), (537.33, 2)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(54)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
