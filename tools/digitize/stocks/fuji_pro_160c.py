"""Fujicolor Pro 160C Professional, data sheet AF3-175E (2005-01).

All four figures are vector art on page 8. Text in the figures is
outlined, so tick values are read from the rendered page and tied to
the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_pro_160c"
PDF = source("af3-175e_pro_160c.pdf")


def main() -> None:
    page = Page(PDF, 7)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(85.43, -4.0), (107.80, -3.5), (130.29, -3.0),
                    (152.50, -2.5), (174.43, -2.0), (196.63, -1.5),
                    (218.56, -1.0), (240.77, -0.5), (262.98, 0.0),
                    (284.70, 0.5)],
                   name="curves.x"),
        y=fit_axis([(283.77, 0.0), (261.68, 0.5), (239.48, 1.0),
                    (217.27, 1.5), (195.07, 2.0), (172.87, 2.5),
                    (150.66, 3.0), (128.46, 3.5), (105.53, 4.0)],
                   name="curves.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 68, 2), "g": subpath(fig, 68, 1),
         "b": subpath(fig, 68, 0)},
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
        x=fit_axis([(345.59, 400), (404.95, 500), (463.26, 600),
                    (522.06, 700)],
                   name="sensitivity.x"),
        y=fit_axis([(222.86, 0.0), (163.95, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 366, 2), "g": subpath(fig, 366, 1),
         "b": subpath(fig, 366, 0), "c4": fig.curve(367)},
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
        x=fit_axis([(333.90, 400), (396.24, 500), (458.72, 600),
                    (521.65, 700)],
                   name="dye_density.x"),
        y=fit_axis([(555.24, 0.0), (489.84, 1.0), (423.99, 2.0)],
                   name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": subpath(fig, 621, 1),
         "midscale": subpath(fig, 621, 0)},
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
        x=fit_axis([(85.14, 1), (145.79, 5), (172.43, 10), (197.94, 20),
                    (231.78, 50), (257.53, 100), (283.49, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(390.15, 150), (404.98, 100), (418.80, 70), (431.61, 50),
                    (451.06, 30), (466.75, 20), (492.90, 10), (506.99, 7),
                    (520.13, 5), (538.89, 3), (554.48, 2)],
                   log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(472)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
