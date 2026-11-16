"""Kodak Royal Generations Paper, publication E-7009 (2002-09, revised
2003-06).

Three vector figures on page 5. The curves are scattered over
drawings: one curve can be two subpaths of different drawings, and
one drawing can hold pieces of two curves or the tick marks.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

ID = "kodak_royal_generations"
PDF = source("e7009_royal_generations.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 4)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux seconds) vs Status A
    # reflection density. B: start of drawing 11, drawing 8, rest of
    # 11. G: third subpath of 11, then the first of 12. R: second
    # subpath of 12.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(86.94, -4.0), (121.99, -3.0), (157.02, -2.0),
                    (192.06, -1.0), (227.10, 0.0), (262.14, 1.0)]),
        y=Axis.fit([(261.92, 0.0), (218.04, 1.0), (174.10, 2.0),
                    (130.22, 3.0), (86.28, 4.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve((12, 1)),
            "g": fig.curve((11, 2), (12, 0)),
            "b": fig.curve((11, 0), 8, (11, 1)),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density, "D=1.0": each dye peaks at 1.0. Drawing
    # 17 holds the tick marks and, last, the first part of cyan.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(373.75, 400), (435.12, 500), (496.49, 600),
                    (557.87, 700)]),
        y=Axis.fit([(263.81, 0.0), (238.18, 0.2), (212.55, 0.4),
                    (186.93, 0.6), (161.30, 0.8), (135.68, 1.0),
                    (110.05, 1.2)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve((17, -1), (18, 0)),
            "magenta": fig.curve((18, 1), 19),
            "yellow": fig.curve(15),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), grid every 50 nm
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(227.85, 250), (247.95, 300), (268.05, 350),
                    (288.14, 400), (308.24, 450), (328.33, 500),
                    (348.43, 550), (368.53, 600), (388.62, 650),
                    (408.72, 700), (428.38, 750)]),
        y=Axis.fit([(381.55, 2.0), (419.42, 1.0), (457.28, 0.0),
                    (495.15, -1.0), (533.02, -2.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(24), "g": fig.curve((23, 1)), "b": fig.curve((23, 0))},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)


if __name__ == "__main__":
    main()
