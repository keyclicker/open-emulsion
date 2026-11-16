"""Kodak Professional Ektar 100, publication E-4046 (2025-01).

All four figures are vector art on page 4. The curve paths are the
same as in the 2016-02 revision.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_ektar_100"
PDF = source("e4046_ektar_100_2025-01.pdf")


def main() -> None:
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    # The log H axis runs -3.0 to 2.0 here, not -4.0 to 1.0
    fig = Figure(
        page,
        x=Axis.fit([(81.19, -3.0), (118.09, -2.0), (155.02, -1.0),
                    (191.91, 0.0), (228.80, 1.0), (265.70, 2.0)]),
        y=Axis.fit([(292.41, 0.0), (246.30, 1.0), (200.20, 2.0),
                    (154.03, 3.0), (107.92, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(33), "g": fig.curve(32), "b": fig.curve(31)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(74.19, 250), (94.25, 300), (114.27, 350),
                    (134.34, 400), (154.35, 450), (174.42, 500),
                    (194.48, 550), (214.50, 600), (234.57, 650),
                    (254.59, 700), (274.65, 750)]),
        y=Axis.fit([(508.04, 0.0), (457.56, 1.0), (407.03, 2.0),
                    (356.56, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(50), "g": fig.curve(49), "b": fig.curve(48)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(357.45, 400), (388.18, 450), (418.92, 500),
                    (449.58, 550), (480.31, 600), (511.04, 650),
                    (541.78, 700)]),
        y=Axis.fit([(290.39, 0.0), (253.54, 0.5), (216.63, 1.0),
                    (179.78, 1.5), (142.87, 2.0), (106.02, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(68), 400, 700),
            "midscale": reach_edges(fig, fig.curve(67), 400, 700),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(347.58, 1), (369.52, 2), (382.38, 3), (391.46, 4),
                    (398.54, 5), (404.27, 6), (409.17, 7), (413.41, 8),
                    (417.12, 9), (420.48, 10), (442.42, 20), (455.23, 30),
                    (464.36, 40), (471.39, 50), (477.17, 60), (482.07, 70),
                    (486.30, 80), (490.02, 90), (493.33, 100),
                    (515.27, 200), (528.12, 300), (537.21, 400),
                    (544.28, 500), (550.07, 600)], log=True),
        y=Axis.fit([(511.23, 1), (491.22, 2), (479.48, 3), (471.21, 4),
                    (464.75, 5), (459.47, 6), (455.03, 7), (451.14, 8),
                    (447.73, 9), (444.75, 10), (424.67, 20), (413.00, 30),
                    (404.66, 40), (398.27, 50), (392.99, 60), (388.54, 70),
                    (384.65, 80), (381.25, 90), (378.19, 100),
                    (358.18, 200)], log=True),
    )
    table = fig.resample(
        {"r": fig.curve(114), "g": fig.curve(113), "b": fig.curve(112)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
