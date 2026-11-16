"""Kodak Professional Portra 400NC, publication E-4040 (2009-02).

All four figures are vector art on page 10 of the sheet shared by
Portra 160NC, 160VC, 400NC, 400VC and 800. The spectral-sensitivity
figure is the one printed for 400VC too.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_portra_400nc"
PDF = source("e4040_portra_films_2009-02.pdf")


def main() -> None:
    page = Page(PDF, 9)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(81.68, -4.0), (118.56, -3.0), (155.45, -2.0),
                    (192.37, -1.0), (229.26, 0.0), (266.14, 1.0)]),
        y=Axis.fit([(258.59, 0.0), (212.48, 1.0), (166.36, 2.0),
                    (120.19, 3.0), (74.08, 4.0)]),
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
        x=Axis.fit([(74.24, 250), (94.29, 300), (114.31, 350),
                    (134.36, 400), (154.38, 450), (174.43, 500),
                    (194.49, 550), (214.50, 600), (234.56, 650),
                    (254.57, 700), (274.62, 750)]),
        y=Axis.fit([(476.23, 0.0), (438.37, 1.0), (400.57, 2.0),
                    (362.71, 3.0), (324.85, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(36), "g": fig.curve(35), "b": fig.curve(34)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(357.58, 400), (388.31, 450), (419.04, 500),
                    (449.70, 550), (480.43, 600), (511.15, 650),
                    (541.88, 700)]),
        y=Axis.fit([(258.40, 0.0), (220.91, 0.5), (184.04, 1.0),
                    (147.17, 1.5), (110.30, 2.0), (73.40, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(55), 400, 700),
            "midscale": reach_edges(fig, fig.curve(54), 400, 700),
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
        x=Axis.fit([(348.88, 1), (370.86, 2), (383.73, 3), (392.83, 4),
                    (399.92, 5), (405.66, 6), (410.57, 7), (414.81, 8),
                    (418.53, 9), (421.89, 10), (443.87, 20), (456.69, 30),
                    (465.85, 40), (472.88, 50), (478.67, 60), (483.58, 70),
                    (487.82, 80), (491.54, 90), (494.85, 100), (516.83, 200),
                    (529.71, 300), (538.81, 400), (545.89, 500), (551.68, 600)],
                   log=True),
        y=Axis.fit([(487.76, 1), (466.07, 2), (453.35, 3), (444.39, 4),
                    (437.39, 5), (431.67, 6), (426.84, 7), (422.63, 8),
                    (418.94, 9), (415.70, 10), (393.94, 20), (381.30, 30),
                    (372.26, 40), (365.33, 50), (359.61, 60), (354.79, 70),
                    (350.58, 80), (346.89, 90), (343.57, 100), (321.89, 200)],
                   log=True),
    )
    table = fig.resample(
        {"r": fig.curve(102), "g": fig.curve(101), "b": fig.curve(100)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
