"""Fujicolor Positive Film Eterna-CP 3523XD, Ref. No. KB-1004E
(printed 2010-05).

An Illustrator brochure: every figure is vector art on page 1, traced
by hand (curves of 3-8 Béziers, grid lines up to 1 pt off a regular
scale), so the axes are least-squares fits through the grid lines.
Text is outlined: tick values are read from the rendered page.
"""

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_eterna_cp_3523xd"
PDF = source("fuji_kb-1004e_eterna_cp_3523xd.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 0)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: relative log H vs Status A density.
    # No numbers on the x axis, only a 0.5 bracket between two grid
    # lines: the first grid line is put at 0.5. G and B are drawn
    # shifted (see stock.toml) and are written as drawn.
    # ----------------------------------------------------------------

    lines = [83.74, 102.43, 120.16, 138.45, 156.58, 174.48,
             193.00, 212.11, 229.41, 247.27, 265.83, 285.27]
    fig = Figure(
        page,
        x=Axis.fit([(x, 0.5 * (k + 1)) for k, x in enumerate(lines)],
                   tolerance=HAND_DRAWN),
        y=Axis.fit([(229.89, 0.0), (211.13, 0.5), (192.37, 1.0),
                    (173.60, 1.5), (155.21, 2.0), (136.45, 2.5),
                    (118.06, 3.0), (100.03, 3.5), (81.82, 4.0),
                    (62.69, 4.5)]),
    )
    table = fig.resample(
        {"r": fig.curve(2005), "g": fig.curve(2004), "b": fig.curve(2003)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10, relative. The red-sensitive layer
    # is drawn in two pieces (below 434 nm and 646-715 nm).
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(367.35, 400), (398.12, 450), (428.89, 500),
                    (459.32, 550), (489.74, 600), (519.83, 650),
                    (550.26, 700)]),
        y=Axis.fit([(465.31, 0.0), (425.82, 1.0), (386.84, 2.0),
                    (348.90, 3.0)], tolerance=HAND_DRAWN),
    )
    table = fig.resample(
        {
            "r": fig.curve(2283, 2282),
            "g": fig.curve(2288),
            "b": fig.curve(2287),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral density: three dyes and the "Gray" they add up to.
    # The frame's top and bottom edges (labelled 2.0 and 0.0) are off
    # the evenly spaced inner lines by 2.4 and 0.6 pt: y uses the
    # inner lines only.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(647.81, 400), (698.39, 500), (746.02, 600),
                    (794.84, 700)], tolerance=HAND_DRAWN),
        y=Axis.fit([(205.24, 0.5), (157.01, 1.0), (108.79, 1.5)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(2197),
            "magenta": fig.curve(2198),
            "yellow": fig.curve(2199),
            "midscale": fig.curve(2196),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # Contrast transfer function: log-log, one curve, in percent.
    # The response lines below 60 are far off a log scale (the 10
    # line by 4 pt): y uses the lines the curve runs through.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(101.17, 1), (126.36, 2), (159.79, 5), (186.43, 10),
                    (211.62, 20), (226.15, 30), (236.80, 40), (245.04, 50),
                    (270.23, 100)], log=True),
        y=Axis.fit([(352.70, 100), (356.10, 90), (359.97, 80), (364.33, 70),
                    (370.14, 60)], log=True, tolerance=HAND_DRAWN),
    )
    table = fig.resample({"all": fig.curve(2046)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
