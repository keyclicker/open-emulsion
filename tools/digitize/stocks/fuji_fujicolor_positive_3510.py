"""Fujicolor Positive Film F-CP 3510 / 3610, Ref. No. KB-301E (printed
2007-11).

An Illustrator brochure laid out like the Eterna-CP one: four vector
figures on page 1, all text outlined, tick values read from the
rendered page.
"""

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_fujicolor_positive_3510"
PDF = source("fuji_kb-301e_f-cp_3510.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 0)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: relative log H vs Status A density.
    # The axis carries no numbers, only a 0.5 bracket between two grid
    # lines: 0.0 is put on the left edge of the frame. G and B are
    # drawn shifted (see stock.toml) and are written as drawn.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(306.83, 0.0), (332.38, 0.5), (357.93, 1.0),
                    (383.48, 1.5), (409.02, 2.0), (434.57, 2.5),
                    (460.12, 3.0), (485.66, 3.5), (511.21, 4.0),
                    (536.76, 4.5), (562.30, 5.0)]),
        y=Axis.fit([(276.36, 0.0), (250.77, 0.5), (225.19, 1.0),
                    (199.60, 1.5), (174.01, 2.0), (148.42, 2.5),
                    (122.84, 3.0), (97.25, 3.5), (71.66, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(138), "g": fig.curve(137), "b": fig.curve(136)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10, relative. The red-sensitive layer
    # is drawn in two pieces (below 442 nm and 630-724 nm).
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(351.39, 400), (379.03, 450), (406.66, 500),
                    (434.29, 550), (461.93, 600), (489.56, 650),
                    (517.20, 700), (544.83, 750)]),
        y=Axis.fit([(551.38, 0.0), (507.97, 1.0), (464.55, 2.0),
                    (421.14, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(104, 106), "g": fig.curve(105), "b": fig.curve(103)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral density: three dyes and the "Gray" they add up to
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(52.70, 400), (113.38, 500), (174.66, 600),
                    (235.93, 700)]),
        y=Axis.fit([(299.31, 0.0), (239.50, 0.5), (179.75, 1.0),
                    (120.01, 1.5), (60.31, 2.0)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(97),
            "magenta": fig.curve(98),
            "yellow": fig.curve(96),
            "midscale": fig.curve(95),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # Contrast transfer function: log-log, one curve, published as a
    # fraction and written in percent. The grid is traced by hand
    # (lines up to 1.2 pt off a log scale).
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(52.65, 1), (83.29, 2), (121.02, 5), (151.66, 10),
                    (179.42, 20), (197.03, 30), (209.70, 40), (219.89, 50),
                    (250.17, 100)], log=True, tolerance=HAND_DRAWN),
        y=Axis.fit([(381.89, 100), (386.88, 90), (393.37, 80), (398.44, 70),
                    (404.86, 60), (413.64, 50), (422.69, 40), (435.46, 30),
                    (453.40, 20), (482.83, 10)],
                   log=True, tolerance=HAND_DRAWN),
    )
    table = fig.resample({"all": fig.curve(99)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
