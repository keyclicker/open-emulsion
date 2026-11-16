"""Fujicolor Positive Film Eterna-CP 3513DI / 3613DI, Ref. No. KB-505E
(printed 2007-07).

An Illustrator brochure: all four figures are vector art on page 1,
all text is outlined, so tick values are read from the rendered page.
"""

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "fuji_eterna_cp_3513di"
PDF = source("fuji_kb-505e_eterna_cp_3513di.pdf")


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
        x=Axis.fit([(331.69, 0.0), (352.68, 0.5), (373.67, 1.0),
                    (394.65, 1.5), (415.64, 2.0), (436.63, 2.5),
                    (457.62, 3.0), (478.61, 3.5), (499.60, 4.0),
                    (520.59, 4.5), (541.58, 5.0)]),
        y=Axis.fit([(272.17, 0.0), (251.14, 0.5), (230.12, 1.0),
                    (209.10, 1.5), (188.08, 2.0), (167.06, 2.5),
                    (146.04, 3.0), (125.02, 3.5), (104.00, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(1183), "g": fig.curve(1182), "b": fig.curve(1181)},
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
        x=Axis.fit([(351.93, 400), (376.82, 450), (401.71, 500),
                    (426.61, 550), (451.50, 600), (476.40, 650),
                    (501.29, 700), (526.19, 750)]),
        y=Axis.fit([(556.23, 0.0), (517.12, 1.0), (478.01, 2.0),
                    (438.90, 3.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve(1155, 1157),
            "g": fig.curve(1156),
            "b": fig.curve(1154),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral density: three dyes and the "Gray" they add up to
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(70.59, 400), (126.98, 500), (183.36, 600),
                    (239.75, 700)]),
        y=Axis.fit([(322.40, 0.0), (267.82, 0.5), (213.24, 1.0),
                    (158.66, 1.5), (104.07, 2.0)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(1368),
            "magenta": fig.curve(1369),
            "yellow": fig.curve(1367),
            "midscale": fig.curve(1366),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # Contrast transfer function: log-log, one curve, published as a
    # fraction and written in percent. The grid is traced by hand
    # (lines up to 1 pt off a log scale).
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(70.48, 1), (96.74, 2), (129.10, 5), (155.38, 10),
                    (179.18, 20), (194.29, 30), (205.16, 40), (213.90, 50),
                    (239.87, 100)], log=True, tolerance=HAND_DRAWN),
        y=Axis.fit([(443.63, 100), (447.91, 90), (452.65, 80), (457.82, 70),
                    (463.33, 60), (470.87, 50), (478.62, 40), (489.58, 30),
                    (504.96, 20), (530.20, 10)],
                   log=True, tolerance=HAND_DRAWN),
    )
    table = fig.resample({"all": fig.curve(1380)}, per_decade=20)
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
