"""Kodak Professional Portra 800, publication E-4040 (2025-01).

Vector art on pages 4 and 5. The curve paths are the same as in the
2016-02 revision. Besides the normal process (EI 800) the sheet plots
characteristic curves for push 1 (EI 1600) and push 2 (EI 3200).
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_portra_800"
PDF = source("e4040_portra_800_2025-01.pdf")


def main() -> None:
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    # EI 800, normal process. The -2.0 and -3.0 labels are swapped in
    # print; the ticks themselves are evenly spaced
    fig = Figure(
        page,
        x=Axis.fit([(81.64, -4.0), (118.53, -3.0), (155.46, -2.0),
                    (192.35, -1.0), (229.28, 0.0), (266.17, 1.0)]),
        y=Axis.fit([(258.89, 0.0), (212.80, 1.0), (166.71, 2.0),
                    (120.56, 3.0), (74.47, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(12), "g": fig.curve(11), "b": fig.curve(10)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # EI 1600, push 1
    fig = Figure(
        page,
        x=Axis.fit([(81.13, -4.0), (118.02, -3.0), (154.94, -2.0),
                    (191.82, -1.0), (228.74, 0.0), (265.63, 1.0)]),
        y=Axis.fit([(498.52, 0.0), (452.39, 1.0), (406.32, 2.0),
                    (360.19, 3.0), (314.06, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(27), "g": fig.curve(26), "b": fig.curve(25)},
        step=0.02,
    )
    write_csv(out / "curves_push1.csv", "log_exposure", table)
    fig.overlay(qa / "curves_push1.png", table)

    # EI 3200, push 2
    fig = Figure(
        page,
        x=Axis.fit([(357.64, -4.0), (394.54, -3.0), (431.47, -2.0),
                    (468.36, -1.0), (505.30, 0.0), (542.19, 1.0)]),
        y=Axis.fit([(255.52, 0.0), (209.42, 1.0), (163.25, 2.0),
                    (117.14, 3.0), (70.98, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(45), "g": fig.curve(44), "b": fig.curve(43)},
        step=0.02,
    )
    write_csv(out / "curves_push2.csv", "log_exposure", table)
    fig.overlay(qa / "curves_push2.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(350.17, 250), (370.24, 300), (390.32, 350),
                    (410.39, 400), (430.46, 450), (450.58, 500),
                    (470.65, 550), (490.72, 600), (510.80, 650),
                    (530.87, 700), (550.94, 750)]),
        y=Axis.fit([(465.37, 0.0), (427.43, 1.0), (389.54, 2.0),
                    (351.61, 3.0), (313.67, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(65), "g": fig.curve(64), "b": fig.curve(63)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    page = Page(PDF, 4)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(81.09, 400), (111.78, 450), (142.54, 500),
                    (173.30, 550), (203.99, 600), (234.75, 650),
                    (265.44, 700)]),
        y=Axis.fit([(286.12, 0.0), (249.27, 0.5), (212.41, 1.0),
                    (175.49, 1.5), (138.63, 2.0), (101.77, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(33), 400, 700),
            "midscale": reach_edges(fig, fig.curve(34), 400, 700),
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
        x=Axis.fit([(71.57, 1), (93.52, 2), (106.35, 3), (115.47, 4),
                    (122.54, 5), (128.30, 6), (133.17, 7), (137.41, 8),
                    (141.13, 9), (144.48, 10), (166.43, 20), (179.26, 30),
                    (188.37, 40), (195.39, 50), (201.20, 60), (206.08, 70),
                    (210.26, 80), (214.04, 90), (217.34, 100),
                    (239.28, 200), (252.11, 300), (261.23, 400),
                    (268.30, 500), (274.05, 600)], log=True),
        y=Axis.fit([(498.66, 1), (478.62, 2), (466.98, 3), (458.66, 4),
                    (452.21, 5), (446.94, 6), (442.51, 7), (438.62, 8),
                    (435.23, 9), (432.18, 10), (412.21, 20), (400.49, 30),
                    (392.17, 40), (385.72, 50), (380.45, 60), (376.02, 70),
                    (372.20, 80), (368.81, 90), (365.76, 100),
                    (345.66, 200)], log=True),
    )
    table = fig.resample(
        {"r": fig.curve(82), "g": fig.curve(81), "b": fig.curve(80)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
