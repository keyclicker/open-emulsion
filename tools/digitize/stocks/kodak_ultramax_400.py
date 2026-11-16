"""Kodak UltraMax 400, publication E-7023 (2016-02).

Three vector figures on page 4; the sheet has no MTF.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_ultramax_400"
PDF = source("e7023_ultramax_400_2016-02.pdf")


def main() -> None:
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(81.09, -4.0), (118.04, -3.0), (155.02, -2.0),
                    (191.97, -1.0), (228.91, 0.0), (265.90, 1.0)]),
        y=Axis.fit([(297.35, 0.0), (251.22, 1.0), (205.08, 2.0),
                    (158.88, 3.0), (112.75, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(35), "g": fig.curve(34), "b": fig.curve(33)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(76.62, 250), (96.71, 300), (116.80, 350),
                    (136.89, 400), (156.99, 450), (177.12, 500),
                    (197.21, 550), (217.30, 600), (237.39, 650),
                    (257.48, 700), (277.57, 750)]),
        y=Axis.fit([(522.61, 0.0), (484.72, 1.0), (446.84, 2.0),
                    (408.91, 3.0), (371.03, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(52), "g": fig.curve(51), "b": fig.curve(50)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    # The frame and ticks are drawn twice, up to 0.18 pt apart. These
    # are the ones drawn with the curves
    fig = Figure(
        page,
        x=Axis.fit([(357.20, 400), (387.92, 450), (418.64, 500),
                    (449.30, 550), (480.02, 600), (510.74, 650),
                    (541.46, 700)]),
        y=Axis.fit([(297.20, 0.0), (260.37, 0.5), (223.53, 1.0),
                    (186.69, 1.5), (149.85, 2.0), (113.02, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(65), 400, 700),
            "midscale": reach_edges(fig, fig.curve(66), 400, 700),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
