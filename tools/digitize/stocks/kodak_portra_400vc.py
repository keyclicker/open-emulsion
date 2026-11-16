"""Kodak Professional Portra 400VC, publication E-4040 (2009-02).

All four figures are vector art on page 11 of the sheet shared by
Portra 160NC, 160VC, 400NC, 400VC and 800. The spectral-sensitivity
figure is the one printed for 400NC too.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_portra_400vc"
PDF = source("e4040_portra_films_2009-02.pdf")


def main() -> None:
    page = Page(PDF, 10)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(94.74, -4.0), (131.62, -3.0), (168.51, -2.0),
                    (205.44, -1.0), (242.33, 0.0), (279.21, 1.0)]),
        y=Axis.fit([(259.92, 0.0), (213.79, 1.0), (167.65, 2.0),
                    (121.45, 3.0), (75.31, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(15), "g": fig.curve(14), "b": fig.curve(13)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(86.24, 250), (106.29, 300), (126.31, 350),
                    (146.36, 400), (166.38, 450), (186.43, 500),
                    (206.49, 550), (226.50, 600), (246.56, 650),
                    (266.57, 700), (286.62, 750)]),
        y=Axis.fit([(476.23, 0.0), (438.37, 1.0), (400.57, 2.0),
                    (362.71, 3.0), (324.85, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(35), "g": fig.curve(34), "b": fig.curve(33)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(369.60, 400), (400.33, 450), (431.06, 500),
                    (461.73, 550), (492.46, 600), (523.20, 650),
                    (553.93, 700)]),
        y=Axis.fit([(259.73, 0.0), (222.88, 0.5), (185.97, 1.0),
                    (149.13, 1.5), (112.22, 2.0), (75.38, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(54), 400, 700),
            "midscale": reach_edges(fig, fig.curve(53), 400, 700),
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
        x=Axis.fit([(360.82, 1), (382.80, 2), (395.68, 3), (404.79, 4),
                    (411.87, 5), (417.61, 6), (422.53, 7), (426.77, 8),
                    (430.49, 9), (433.85, 10), (455.84, 20), (468.67, 30),
                    (477.82, 40), (484.86, 50), (490.65, 60), (495.56, 70),
                    (499.81, 80), (503.53, 90), (506.84, 100), (528.82, 200),
                    (541.70, 300), (550.81, 400), (557.89, 500), (563.69, 600)],
                   log=True),
        y=Axis.fit([(485.41, 1), (463.94, 2), (451.34, 3), (442.47, 4),
                    (435.54, 5), (429.87, 6), (425.10, 7), (420.92, 8),
                    (417.27, 9), (414.06, 10), (392.52, 20), (379.99, 30),
                    (371.04, 40), (364.19, 50), (358.52, 60), (353.75, 70),
                    (349.57, 80), (345.92, 90), (342.64, 100), (321.17, 200)],
                   log=True),
    )
    table = fig.resample(
        {"r": fig.curve(101), "g": fig.curve(100), "b": fig.curve(99)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
