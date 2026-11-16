"""Kodak Gold 200, publication E-7022 (2023-06).

Three vector figures on page 4; the sheet has no MTF. The curve paths
are the same as in the 2016-02 revision, shifted down the page.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_gold_200"
PDF = source("e7022_gold_200_2023-06.pdf")


def main() -> None:
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    # Negative log H is printed with a bar: "3.0" with a bar is -3.0
    fig = Figure(
        page,
        x=Axis.fit([(81.68, -3.0), (127.80, -2.0), (173.93, -1.0),
                    (220.06, 0.0), (266.18, 1.0)]),
        y=Axis.fit([(256.43, 0.0), (210.31, 1.0), (164.18, 2.0),
                    (118.05, 3.0), (71.93, 4.0)]),
    )
    table = fig.resample(
        {
            "r": reach_edges(fig, fig.curve(38), -3.0, 1.0),
            "g": reach_edges(fig, fig.curve(37), -3.0, 1.0),
            "b": reach_edges(fig, fig.curve(36), -3.0, 1.0),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²)
    # ----------------------------------------------------------------

    # Each curve is drawn as one small path per 10 nm. The red record
    # dips under the 0.0 floor of the axis between 470 and 485 nm
    fig = Figure(
        page,
        x=Axis.fit([(74.87, 250), (94.91, 300), (114.98, 350),
                    (135.02, 400), (155.10, 450), (175.13, 500),
                    (195.17, 550), (215.25, 600), (235.28, 650),
                    (255.36, 700), (275.40, 750)]),
        y=Axis.fit([(469.40, 0.0), (431.53, 1.0), (393.67, 2.0),
                    (355.75, 3.0), (317.88, 4.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve(*range(104, 133)),
            "g": fig.curve(*range(82, 104)),
            "b": fig.curve(*range(68, 82)),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(357.09, 400), (418.54, 500), (479.99, 600),
                    (541.44, 700)]),
        y=Axis.fit([(239.75, 0.0), (202.88, 0.5), (166.01, 1.0),
                    (129.14, 1.5), (92.27, 2.0), (55.40, 2.5)]),
    )
    table = fig.resample(
        {
            "dmin": reach_edges(fig, fig.curve(139), 400, 700),
            "midscale": reach_edges(fig, fig.curve(138), 400, 700),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
