"""Fujicolor Pro 400H Professional, data sheet AF3-176E (2005-01).

All four figures are vector art on page 8. Text is outlined, so tick
values are read from the rendered page and tied to the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_pro_400h"
PDF = source("af3-176e_pro_400h.pdf")


def main() -> None:
    page = Page(PDF, 7)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(78.63, -4.0), (99.00, -3.5), (120.35, -3.0),
                    (141.41, -2.5), (161.91, -2.0), (182.41, -1.5),
                    (203.19, -1.0), (223.69, -0.5), (244.47, 0.0),
                    (264.75, 0.5), (285.52, 1.0)], name="curves.x"),
        y=fit_axis([(249.57, 0.0), (228.73, 0.5), (208.24, 1.0),
                    (187.46, 1.5), (166.67, 2.0), (146.46, 2.5),
                    (125.40, 3.0), (105.04, 3.5)], name="curves.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 66, 2), "g": subpath(fig, 66, 1),
         "b": subpath(fig, 66, 0)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")

    # ----------------------------------------------------------------
    # Spectral sensitivity: relative log scale, only a 1.0 interval is
    # printed. 0.0 = lower line of that bracket, 1.0 = upper line.
    # The dashed curve is the 4th (cyan-sensitive) layer.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(346.87, 400), (399.32, 500), (451.96, 600),
                    (504.48, 700)], name="sensitivity.x"),
        y=fit_axis([(206.96, 0.0), (155.83, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 365, 2), "g": subpath(fig, 365, 1),
         "b": subpath(fig, 365, 0), "c4": fig.curve(366)},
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
        x=fit_axis([(334.86, 400), (397.23, 500), (459.76, 600),
                    (522.71, 700)], name="dye_density.x"),
        y=fit_axis([(538.69, 0.0), (502.17, 0.5), (462.58, 1.0),
                    (424.04, 1.5), (386.04, 2.0)], name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": subpath(fig, 624, 1), "midscale": subpath(fig, 624, 0)},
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
        x=fit_axis([(85.80, 1), (149.31, 5), (173.96, 10), (199.11, 20),
                    (230.32, 50), (256.04, 100), (283.91, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(374.29, 150), (389.70, 100), (403.54, 70),
                    (415.82, 50), (435.31, 30), (451.58, 20),
                    (477.22, 10), (490.51, 7), (503.68, 5),
                    (523.29, 3), (538.91, 2)], log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(471)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
