"""Kodak Professional Portra 160NC, publication E-4040 (2009-02).

All four figures are vector art on page 8 of the sheet shared by
Portra 160NC, 160VC, 400NC, 400VC and 800. The spectral-sensitivity
figure is the one printed for 160VC too.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_portra_160nc"
PDF = source("e4040_portra_films_2009-02.pdf")


def main() -> None:
    page = Page(PDF, 7)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(81.63, -4.0), (118.60, -3.0), (155.58, -2.0),
                    (192.59, -1.0), (229.56, 0.0), (266.54, 1.0)]),
        y=Axis.fit([(275.93, 0.0), (229.83, 1.0), (183.73, 2.0),
                    (137.64, 3.0), (91.54, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(16), "g": fig.curve(15), "b": fig.curve(14)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(74.24, 250), (94.31, 300), (114.34, 350),
                    (134.41, 400), (154.44, 450), (174.52, 500),
                    (194.59, 550), (214.62, 600), (234.69, 650),
                    (254.72, 700), (274.79, 750)]),
        y=Axis.fit([(492.33, 0.0), (454.52, 1.0), (416.67, 2.0),
                    (378.86, 3.0), (341.00, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(37), "g": fig.curve(36), "b": fig.curve(35)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(357.65, 400), (388.38, 450), (419.10, 500),
                    (449.76, 550), (480.49, 600), (511.22, 650),
                    (541.95, 700)]),
        y=Axis.fit([(275.10, 0.0), (238.31, 0.5), (201.46, 1.0),
                    (164.66, 1.5), (127.81, 2.0), (91.01, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(56), 400, 700),
            "midscale": reach_edges(fig, fig.curve(55), 400, 700),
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
        x=Axis.fit([(348.87, 1), (370.85, 2), (383.73, 3), (392.83, 4),
                    (399.92, 5), (405.66, 6), (410.57, 7), (414.62, 8),
                    (418.54, 9), (421.90, 10), (443.88, 20), (456.71, 30),
                    (465.86, 40), (472.89, 50), (478.69, 60), (483.60, 70),
                    (487.84, 80), (491.57, 90), (494.88, 100), (516.86, 200),
                    (529.74, 300), (538.84, 400), (545.93, 500), (551.72, 600)],
                   log=True),
        y=Axis.fit([(502.07, 1), (480.51, 2), (467.86, 3), (458.95, 4),
                    (451.99, 5), (446.30, 6), (441.51, 7), (437.32, 8),
                    (433.65, 9), (430.43, 10), (408.80, 20), (396.22, 30),
                    (387.24, 40), (380.35, 50), (374.67, 60), (369.87, 70),
                    (365.68, 80), (362.02, 90), (358.72, 100), (337.16, 200)],
                   log=True),
    )
    table = fig.resample(
        {"r": fig.curve(102), "g": fig.curve(101), "b": fig.curve(106)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
