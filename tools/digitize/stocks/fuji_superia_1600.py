"""Fujicolor Superia 1600, data sheet AF3-145E (2003-02).

All four figures are vector art on page 6. Tick values come from the
text labels next to the grid lines.
"""

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report, subpath

ID = "fuji_superia_1600"
PDF = source("af3-145e_superia_1600.pdf")


def main() -> None:
    page = Page(PDF, 5)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(84.56, -4.0), (106.09, -3.5), (128.27, -3.0),
                    (150.15, -2.5), (171.75, -2.0), (193.36, -1.5),
                    (215.25, -1.0), (236.85, -0.5), (258.45, 0.0),
                    (280.33, 0.5)],
                   name="curves.x"),
        y=fit_axis([(291.41, 0.0), (270.20, 0.5), (248.78, 1.0),
                    (226.93, 1.5), (205.03, 2.0), (183.47, 2.5),
                    (161.63, 3.0), (139.54, 3.5), (118.38, 4.0)],
                   name="curves.y"),
    )
    table = fig.resample(
        {"r": fig.curve(40), "g": fig.curve(41),
         "b": fig.curve(39)},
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
        x=fit_axis([(351.43, 400), (408.94, 500), (465.91, 600),
                    (522.85, 700)],
                   name="sensitivity.x"),
        y=fit_axis([(231.70, 0.0), (174.51, 1.0)], name="sensitivity.y"),
    )
    table = fig.resample(
        {"r": fig.curve(58), "g": fig.curve(57),
         "b": fig.curve(56), "c4": fig.curve(59)},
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
        x=fit_axis([(345.45, 400), (405.79, 500), (466.16, 600),
                    (527.74, 700)],
                   name="dye_density.x"),
        y=fit_axis([(557.93, 0.0), (528.22, 0.5), (498.85, 1.0),
                    (468.54, 1.5), (439.40, 2.0)],
                   name="dye_density.y"),
    )
    table = fig.resample(
        {"dmin": subpath(fig, 68, 1),
         "midscale": subpath(fig, 68, 0)},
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
        x=fit_axis([(86.16, 1), (140.63, 5), (164.67, 10), (188.33, 20),
                    (217.11, 50), (239.35, 100), (263.43, 200)],
                   log=True, name="mtf.x"),
        y=fit_axis([(408.92, 150), (422.76, 100), (434.71, 70), (446.70, 50),
                    (463.37, 30), (477.26, 20), (499.97, 10), (512.88, 7),
                    (524.64, 5), (543.12, 3), (556.68, 2)],
                   log=True, name="mtf.y"),
    )
    table = fig.resample({"all": fig.curve(64)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)
    report(table, "mtf")


if __name__ == "__main__":
    main()
