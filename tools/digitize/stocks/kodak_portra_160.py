"""Kodak Professional Portra 160, publication E-4051 (2025-01).

All four figures are vector art on page 4. The curve paths are the
same as in the 2016-02 revision.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_portra_160"
PDF = source("e4051_portra_160_2025-01.pdf")


def main() -> None:
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    # The 1.0-3.0 ticks step 46.40 pt from the top edge, the frame is
    # 4 x 46.12 pt tall: the fit splits the difference (±0.012 D)
    fig = Figure(
        page,
        x=Axis.fit([(81.45, -4.0), (118.38, -3.0), (155.31, -2.0),
                    (192.19, -1.0), (229.12, 0.0), (266.01, 1.0)]),
        y=Axis.fit([(286.60, 0.0), (241.32, 1.0), (194.92, 2.0),
                    (148.52, 3.0), (102.12, 4.0)]),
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

    # The "2.0" tick is printed as "20"
    fig = Figure(
        page,
        x=Axis.fit([(73.75, 250), (93.80, 300), (113.86, 350),
                    (133.92, 400), (153.93, 450), (173.99, 500),
                    (194.05, 550), (214.10, 600), (234.12, 650),
                    (254.17, 700), (274.23, 750)]),
        y=Axis.fit([(499.57, -1.0), (461.68, 0.0), (423.80, 1.0),
                    (385.86, 2.0), (347.98, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(51), "g": fig.curve(50), "b": fig.curve(49)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(355.13, 400), (416.63, 500), (478.06, 600),
                    (539.49, 700)]),
        y=Axis.fit([(285.51, 0.0), (248.62, 0.5), (211.79, 1.0),
                    (174.89, 1.5), (138.06, 2.0), (101.16, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(66), 400, 700),
            "midscale": reach_edges(fig, fig.curve(65), 400, 700),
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
        x=Axis.fit([(349.00, 1), (370.92, 2), (383.76, 3), (392.83, 4),
                    (399.90, 5), (405.67, 6), (410.52, 7), (414.75, 8),
                    (418.51, 9), (421.81, 10), (443.73, 20), (456.57, 30),
                    (465.70, 40), (472.76, 50), (478.48, 60), (483.38, 70),
                    (487.61, 80), (491.33, 90), (494.68, 100),
                    (516.59, 200), (529.43, 300), (538.51, 400),
                    (545.57, 500), (551.35, 600)], log=True),
        y=Axis.fit([(503.51, 1), (483.44, 2), (471.78, 3), (463.45, 4),
                    (456.99, 5), (451.72, 6), (447.27, 7), (443.38, 8),
                    (439.98, 9), (436.93, 10), (416.93, 20), (405.20, 30),
                    (396.87, 40), (390.48, 50), (385.20, 60), (380.76, 70),
                    (376.87, 80), (373.47, 90), (370.41, 100),
                    (350.42, 200)], log=True),
    )
    table = fig.resample(
        {"r": fig.curve(112), "g": fig.curve(111), "b": fig.curve(110)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
