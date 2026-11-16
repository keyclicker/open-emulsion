"""Kodak Gold 100, publication E-7022 "GOLD 100 and 200 Films" (2007-02).

Three vector figures on page 4; the sheet has no MTF. Only the
characteristic curves are Gold 100's own: the sheet prints a single
spectral-sensitivity and a single spectral-dye-density figure for both
films, the same figures as in the later Gold 200 revisions.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_still import reach_edges

ID = "kodak_gold_100"
PDF = source("e7022_gold_100_200_2007-02.pdf")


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
        y=Axis.fit([(267.93, 0.0), (221.81, 1.0), (175.68, 2.0),
                    (129.55, 3.0), (83.42, 4.0)]),
    )

    # One drawing holds the three curves as subpaths, top to bottom
    b, g, r = ([line] for line in fig.curve(10))
    table = fig.resample(
        {
            "r": reach_edges(fig, r, -3.0, 1.0),
            "g": reach_edges(fig, g, -3.0, 1.0),
            "b": reach_edges(fig, b, -3.0, 1.0),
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
        x=Axis.fit([(350.88, 250), (370.92, 300), (391.00, 350),
                    (411.03, 400), (431.11, 450), (451.15, 500),
                    (471.18, 550), (491.26, 600), (511.29, 650),
                    (531.37, 700), (551.41, 750)]),
        y=Axis.fit([(205.89, 0.0), (168.02, 1.0), (130.16, 2.0),
                    (92.24, 3.0), (54.38, 4.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve(*range(61, 90)),
            "g": fig.curve(*range(39, 61)),
            "b": fig.curve(*range(25, 39)),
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
        y=Axis.fit([(482.13, 0.0), (445.26, 0.5), (408.39, 1.0),
                    (371.52, 1.5), (334.65, 2.0), (297.78, 2.5)]),
    )

    # The two curves are cut into three drawings; the middle one
    # carries the end of the upper curve and the start of the lower
    upper, (upper_end, lower), lower_end = (fig.curve(i) for i in (91, 92, 93))
    table = fig.resample(
        {
            "dmin": reach_edges(fig, [lower, *lower_end], 400, 700),
            "midscale": reach_edges(fig, [*upper, upper_end], 400, 700),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
