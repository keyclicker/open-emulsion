"""Kodak Vision Premier Color Print Film 2393, H-1-2393t (1998-09).

The only edition found ("New 9-98"); the film is discontinued. All
five figures are vector art: MTF on page 4, the rest on page 5.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_cine import fit_axis, pieces, scaled

ID = "kodak_vision_premier_2393"
PDF = source("h12393t_1998-09_filmdoc_lab_h12393t.pdf")


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%). The grid is hand
    # drawn: its lines stray up to 0.9 pt from a log scale.
    # ----------------------------------------------------------------

    page = Page(PDF, 3)
    fig = Figure(
        page,
        x=fit_axis([(350.59, 1), (372.26, 2), (384.91, 3), (394.24, 4),
                    (400.86, 5), (407.49, 6), (411.65, 7), (415.37, 8),
                    (418.92, 9), (422.24, 10), (444.81, 20), (458.06, 30),
                    (466.49, 40), (473.71, 50), (480.34, 60), (485.15, 70),
                    (489.07, 80), (492.38, 90), (495.39, 100),
                    (516.76, 200), (529.41, 300), (538.74, 400),
                    (545.66, 500), (552.89, 600)], log=True, tolerance=0.01),
        y=fit_axis([(553.78, 1), (534.20, 2), (521.55, 3), (513.72, 4),
                    (507.39, 5), (501.37, 6), (497.15, 7), (493.23, 8),
                    (489.62, 9), (486.91, 10), (466.73, 20), (454.98, 30),
                    (446.24, 40), (440.22, 50), (434.80, 60), (430.58, 70),
                    (426.66, 80), (423.35, 90), (420.04, 100),
                    (400.78, 200)], log=True, tolerance=0.01),
    )
    table = fig.resample(
        {
            "r": pieces(page, (17, 0)),
            "g": pieces(page, (17, 1)),
            "b": pieces(page, (17, 2)),
        },
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    page = Page(PDF, 4)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs Status A density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(95.59, -1.0), (141.67, 0.0), (187.75, 1.0),
                    (233.83, 2.0), (279.90, 3.0)]),
        y=Axis.fit([(293.87, 0.0), (263.11, 1.0), (232.37, 2.0),
                    (201.61, 3.0), (170.86, 4.0), (140.12, 5.0),
                    (109.36, 6.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(3), "g": fig.curve(2), "b": fig.curve(4)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Diffuse rms granularity: σ_D (log axis, right) vs log H, and
    # the density curves the sheet reads it against (left axis)
    # ----------------------------------------------------------------

    log_h = Axis.fit([(357.96, 0.0), (419.40, 1.0), (480.84, 2.0),
                      (542.28, 3.0)])

    # Hand-placed σ_D ticks: .005 to .010 are evenly spaced
    sigma = fit_axis(
        [(414.13, 0.001), (400.99, 0.002), (393.99, 0.003),
         (387.86, 0.004), (382.60, 0.005), (379.53, 0.007),
         (376.91, 0.008), (374.28, 0.009), (371.21, 0.010),
         (357.20, 0.020), (351.95, 0.030), (345.35, 0.040),
         (340.11, 0.050), (326.90, 0.100)],
        log=True, tolerance=0.03,
    )

    fig = Figure(page, x=log_h, y=sigma)
    table = fig.resample(
        {
            "r": pieces(page, 29),
            "g": pieces(page, (31, 1)),
            "b": pieces(page, (31, 0)),
        },
        step=0.02,
    )
    write_csv(out / "granularity.csv", "log_exposure", scaled(table, 1000))
    fig.overlay(qa / "granularity.png", table)

    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(413.87, 0.0), (404.64, 0.2), (395.41, 0.4),
                    (386.19, 0.6), (376.96, 0.8), (367.74, 1.0),
                    (358.52, 1.2), (349.29, 1.4), (340.07, 1.6),
                    (330.84, 1.8), (321.61, 2.0), (312.39, 2.2),
                    (303.16, 2.4), (293.94, 2.6), (284.72, 2.8),
                    (275.49, 3.0), (266.27, 3.2), (257.04, 3.4),
                    (247.82, 3.6), (238.59, 3.8), (229.36, 4.0)]),
    )

    # The R and G curves end on one point, under stacked labels "G"
    # over "R": G is taken as the upper curve, as in the
    # Sensitometric Curves figure.
    table = fig.resample(
        {
            "r": pieces(page, (28, 1)),
            "g": pieces(page, 30),
            "b": pieces(page, (28, 0)),
        },
        step=0.02,
    )
    write_csv(out / "granularity_density.csv", "log_exposure", table)
    fig.overlay(qa / "granularity_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (ergs/cm²), density 1.0
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(95.63, 250), (115.70, 300), (135.78, 350),
                    (155.85, 400), (175.93, 450), (196.00, 500),
                    (216.08, 550), (236.15, 600), (256.23, 650),
                    (276.30, 700)]),
        y=Axis.fit([(573.82, -3.0), (535.95, -2.0), (498.09, -1.0),
                    (460.22, 0.0), (422.35, 1.0)]),
    )

    # Drawing 20, an unlabelled branch at 358-388 nm, is left out:
    # nothing says which record it belongs to.
    table = fig.resample(
        {
            "r": pieces(page, (18, 1)),
            "g": pieces(page, 19),
            "b": pieces(page, (18, 0)),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: three dyes and their visual neutral
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(362.75, 350), (385.77, 400), (408.79, 450),
                    (431.81, 500), (454.83, 550), (477.84, 600),
                    (500.86, 650), (523.88, 700), (546.90, 750)]),
        y=Axis.fit([(645.71, 0.0), (619.37, 0.2), (593.04, 0.4),
                    (566.70, 0.6), (540.37, 0.8), (514.03, 1.0),
                    (487.70, 1.2), (461.36, 1.4)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(45),
            "magenta": fig.curve(46),
            "yellow": fig.curve(44),
            "midscale": fig.curve(47),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
