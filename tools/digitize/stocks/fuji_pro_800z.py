"""Fujicolor Pro 800Z Professional, data sheet AF3-177E (2005-01).

All four figures are vector art on page 8. Text in the figures is
outlined, so tick values are read from the rendered page and tied to
the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_pro_800z"
PDF = source("af3-177e_pro_800z.pdf")


def main() -> None:
    page = Page(PDF, 7)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(79.17, -4.0), (99.54, -3.5), (120.89, -3.0),
                    (141.96, -2.5), (162.46, -2.0), (182.97, -1.5),
                    (203.75, -1.0), (224.25, -0.5), (245.04, 0.0),
                    (265.32, 0.5), (286.10, 1.0)],
                   name="curves.x"),
        y=fit_axis([(250.74, 0.0), (229.90, 0.5), (209.41, 1.0),
                    (188.63, 1.5), (167.84, 2.0), (147.63, 2.5),
                    (126.57, 3.0), (106.21, 3.5)],
                   name="curves.y"),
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
    # The dashed curve is the 4th colour-sensitive layer.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(351.02, 400), (403.74, 500), (456.09, 600),
                    (508.59, 700)],
                   name="sensitivity.x"),
        y=fit_axis([(206.59, 0.0), (155.45, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": subpath(fig, 361, 2), "g": subpath(fig, 361, 1),
         "b": subpath(fig, 361, 0), "c4": fig.curve(362)},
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
        x=fit_axis([(335.40, 400), (398.78, 500), (461.06, 600),
                    (523.48, 700)],
                   name="dye_density.x"),
        y=fit_axis([(541.75, 0.0), (505.22, 0.5), (465.62, 1.0),
                    (427.35, 1.5), (389.07, 2.0)],
                   name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": subpath(fig, 624, 1),
         "midscale": subpath(fig, 624, 0)},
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
        x=fit_axis([(87.38, 1), (150.90, 5), (175.87, 10), (200.71, 20),
                    (231.92, 50), (257.64, 100), (285.52, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(376.85, 150), (392.21, 100), (406.01, 70), (418.24, 50),
                    (437.66, 30), (453.88, 20), (479.44, 10), (492.68, 7),
                    (505.80, 5), (525.35, 3), (540.92, 2)],
                   log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(471)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
