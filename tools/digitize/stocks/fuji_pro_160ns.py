"""Fujicolor Pro 160NS Professional, Japanese data sheet 163AR109A (2004-07).

All four figures are vector art on page 8. Text in the figures is
outlined, so tick values are read from the rendered page and tied to
the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_pro_160ns"
PDF = source("163ar109a_pro_160ns_jp.pdf")


def main() -> None:
    page = Page(PDF, 7)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(88.39, -4.0), (110.74, -3.5), (132.93, -3.0),
                    (155.13, -2.5), (177.32, -2.0), (199.51, -1.5),
                    (221.70, -1.0), (243.90, -0.5), (266.09, 0.0)],
                   name="curves.x"),
        y=fit_axis([(295.86, 0.0), (273.78, 0.5), (251.59, 1.0),
                    (229.39, 1.5), (207.20, 2.0), (185.00, 2.5),
                    (162.81, 3.0), (140.61, 3.5), (117.70, 4.0)],
                   name="curves.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 90, 2), "g": subpath(fig, 90, 1),
         "b": subpath(fig, 90, 0)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    # ----------------------------------------------------------------
    # Spectral sensitivity: relative log scale, only a 1.0 interval is
    # printed. 0.0 = lower line of that bracket, 1.0 = upper line.
    # The dashed curve is the 4th colour-sensitive layer.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(343.94, 400), (403.26, 500), (461.51, 600),
                    (520.29, 700)], name="sensitivity.x"),
        y=fit_axis([(235.29, 0.0), (176.41, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 115, 2), "g": subpath(fig, 115, 1),
         "b": subpath(fig, 115, 0), "c4": fig.curve(116)},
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
        x=fit_axis([(332.23, 400), (394.55, 500), (456.98, 600),
                    (519.89, 700)], name="dye_density.x"),
        y=fit_axis([(548.89, 0.0), (483.53, 1.0), (417.71, 2.0)],
                   name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": subpath(fig, 65, 1), "midscale": subpath(fig, 65, 0)},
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
        x=fit_axis([(87.80, 1), (148.46, 5), (175.09, 10), (200.61, 20),
                    (234.46, 50), (260.23, 100), (286.19, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(384.34, 150), (399.17, 100), (412.99, 70),
                    (425.80, 50), (445.26, 30), (460.95, 20),
                    (487.12, 10), (501.21, 7), (514.36, 5),
                    (533.11, 3), (548.71, 2)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(45)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
