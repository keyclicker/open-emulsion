"""Kodak Professional Portra 160VC, publication E-4040 (2009-02).

All four figures are vector art on page 9 of the sheet shared by
Portra 160NC, 160VC, 400NC, 400VC and 800. The spectral-sensitivity
figure is the one printed for 160NC too.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_portra_160vc"
PDF = source("e4040_portra_films_2009-02.pdf")


def main() -> None:
    page = Page(PDF, 8)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(95.17, -4.0), (132.06, -3.0), (168.94, -2.0),
                    (205.87, -1.0), (242.76, 0.0), (279.65, 1.0)]),
        y=Axis.fit([(259.91, 0.0), (213.75, 1.0), (167.60, 2.0),
                    (121.44, 3.0), (75.28, 4.0)]),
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
        x=Axis.fit([(86.24, 250), (106.31, 300), (126.34, 350),
                    (146.41, 400), (166.44, 450), (186.52, 500),
                    (206.59, 550), (226.62, 600), (246.69, 650),
                    (266.72, 700), (286.80, 750)]),
        y=Axis.fit([(476.33, 0.0), (438.52, 1.0), (400.66, 2.0),
                    (362.86, 3.0), (325.00, 4.0)]),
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
        x=Axis.fit([(369.53, 400), (400.28, 450), (431.02, 500),
                    (461.70, 550), (492.45, 600), (523.19, 650),
                    (553.94, 700)]),
        y=Axis.fit([(259.31, 0.0), (222.48, 0.5), (185.57, 1.0),
                    (148.73, 1.5), (111.83, 2.0), (74.99, 2.5)]),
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
        x=Axis.fit([(360.84, 1), (382.82, 2), (395.70, 3), (404.81, 4),
                    (411.89, 5), (417.64, 6), (422.55, 7), (426.79, 8),
                    (430.51, 9), (433.87, 10), (455.86, 20), (468.69, 30),
                    (477.84, 40), (484.88, 50), (490.67, 60), (495.59, 70),
                    (499.82, 80), (503.55, 90), (506.86, 100), (528.84, 200),
                    (541.72, 300), (550.83, 400), (557.91, 500), (563.71, 600)],
                   log=True),
        y=Axis.fit([(487.30, 1), (465.37, 2), (452.50, 3), (443.43, 4),
                    (436.35, 5), (430.56, 6), (425.68, 7), (421.42, 8),
                    (417.69, 9), (414.41, 10), (392.40, 20), (379.60, 30),
                    (370.46, 40), (363.46, 50), (357.67, 60), (352.79, 70),
                    (348.53, 80), (344.80, 90), (341.44, 100), (319.51, 200)],
                   log=True),
    )
    table = fig.resample(
        {"r": fig.curve(101), "g": fig.curve(100), "b": fig.curve(105)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
