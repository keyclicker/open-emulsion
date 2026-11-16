"""Fujicolor Superia Reala [CS], data sheet AF3-967E (2000-12).

All four figures are vector art on page 4. Text in the figures is
outlined, so tick values are read from the rendered page and tied to
the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_superia_reala_100"
PDF = source("af3-967e_superia_reala.pdf")


def main() -> None:
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(68.51, -4.0), (88.51, -3.5), (109.17, -3.0),
                    (130.55, -2.5), (150.78, -2.0), (171.58, -1.5),
                    (191.82, -1.0), (212.10, -0.5), (233.15, 0.0),
                    (253.81, 0.5), (274.14, 1.0)],
                   name="curves.x"),
        y=fit_axis([(270.67, 0.0), (248.92, 0.5), (228.59, 1.0),
                    (207.92, 1.5), (187.59, 2.0), (167.26, 2.5),
                    (145.92, 3.0), (125.01, 3.5)],
                   name="curves.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 18, 0), "g": subpath(fig, 18, 1),
         "b": fig.curve(17)},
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
        x=fit_axis([(347.65, 400), (399.12, 500), (449.78, 600),
                    (499.78, 700)],
                   name="sensitivity.x"),
        y=fit_axis([(225.59, 0.0), (174.65, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 459, 2), "g": subpath(fig, 459, 1),
         "b": subpath(fig, 459, 0), "c4": fig.curve(605)},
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
        x=fit_axis([(360.01, 400), (401.86, 500), (442.89, 600),
                    (483.21, 700)],
                   name="dye_density.x"),
        y=fit_axis([(560.17, 0.0), (519.43, 0.5), (479.72, 1.0),
                    (438.76, 1.5), (398.40, 2.0)],
                   name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": fig.curve(331),
         "midscale": fig.curve(360)},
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
        x=fit_axis([(83.12, 1), (133.78, 5), (156.80, 10), (179.47, 20),
                    (207.45, 50), (229.47, 100), (250.78, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(387.74, 150), (400.07, 100), (411.74, 70), (423.13, 50),
                    (437.47, 30), (452.47, 20), (473.80, 10), (486.42, 7),
                    (497.42, 5), (515.07, 3), (530.07, 2)],
                   log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(190)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
