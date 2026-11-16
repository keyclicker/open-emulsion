"""Kodak Vision2 500T Color Negative Film 5218 / 7218, H-1-5218t.

Discontinued film. Read from the 2006-03 revision (TI2584.fm), all
figures vector art: sensitometry and MTF on page 3, granularity,
spectral sensitivity and dye density on page 4.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_cine import (camera_stops, fit_axis, pieces,
                                        scaled)

ID = "kodak_vision2_500t_5218"
PDF = source("h15218t_2006-03_filmdoc_5218-Vision2-500T-H-1-5218t.pdf")


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)
    page = Page(PDF, 2)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    # Three log H ticks, exactly 46.11 pt apart. The numbers -4.0 and
    # 0.0 continue that scale 2.1 pt left of the frame edges.
    log_h = Axis.fit([(411.77, -3.0), (457.88, -2.0), (503.99, -1.0)])
    camera_stops(
        log_h,
        [(367.79, -7), (381.98, -6), (396.16, -5), (410.35, -4),
         (424.54, -3), (438.73, -2), (452.91, -1), (467.10, 0),
         (481.29, 1), (495.48, 2), (509.66, 3), (523.85, 4), (538.04, 5),
         (552.23, 6)],
    )

    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(269.14, 0.0), (214.08, 1.0), (159.02, 2.0),
                    (103.97, 3.0)]),
    )
    table = fig.resample(
        {
            "r": pieces(page, (3, 0)),
            "g": pieces(page, (3, 1)),
            "b": pieces(page, (3, 2)),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%). Hand-drawn grid, its
    # lines stray up to 0.9 pt from a log scale.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_axis([(360.13, 1), (381.81, 2), (394.46, 3), (403.80, 4),
                    (410.43, 5), (417.06, 6), (421.22, 7), (424.94, 8),
                    (428.50, 9), (431.81, 10), (454.40, 20), (467.66, 30),
                    (476.09, 40), (483.32, 50), (489.94, 60), (494.76, 70),
                    (498.68, 80), (501.99, 90), (505.01, 100),
                    (526.39, 200), (539.04, 300), (548.38, 400),
                    (555.31, 500), (562.53, 600)], log=True, tolerance=0.01),
        y=fit_axis([(538.58, 1), (519.00, 2), (506.36, 3), (498.53, 4),
                    (492.20, 5), (486.18, 6), (481.96, 7), (478.05, 8),
                    (474.43, 9), (471.72, 10), (451.55, 20), (439.80, 30),
                    (431.07, 40), (425.05, 50), (419.62, 60), (415.41, 70),
                    (411.49, 80), (408.18, 90), (404.87, 100),
                    (385.62, 200)], log=True, tolerance=0.01),
    )
    table = fig.resample(
        {
            "r": pieces(page, (26, 2)),
            "g": pieces(page, (26, 1)),
            "b": pieces(page, (26, 0)),
        },
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    page = Page(PDF, 3)

    # ----------------------------------------------------------------
    # Diffuse rms granularity: σ_D (log axis, right) vs log relative
    # exposure, and the density curves it is read against
    # ----------------------------------------------------------------

    log_rel = Axis.fit([(65.15, 0.0), (111.24, 1.0), (157.34, 2.0),
                        (203.43, 3.0), (249.53, 4.0)])

    # Hand-placed σ_D ticks: .001-.010 spans 62.0 pt, .010-.100 56.6
    sigma = fit_axis(
        [(246.60, 0.001), (229.45, 0.002), (216.85, 0.003),
         (208.99, 0.004), (203.74, 0.005), (196.33, 0.007),
         (184.57, 0.010), (167.41, 0.020), (158.88, 0.030),
         (144.78, 0.050), (127.98, 0.100)],
        log=True, tolerance=0.035,
    )

    fig = Figure(page, x=log_rel, y=sigma)
    table = fig.resample(
        {
            "r": pieces(page, 17),
            "g": pieces(page, 15),
            "b": pieces(page, (14, 1)),
        },
        step=0.02,
    )
    write_csv(out / "granularity.csv", "log_exposure", scaled(table, 1000))
    fig.overlay(qa / "granularity.png", table)

    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(246.46, 0.0), (234.17, 0.2), (221.87, 0.4),
                    (209.58, 0.6), (197.29, 0.8), (184.99, 1.0),
                    (172.70, 1.2), (160.40, 1.4), (148.11, 1.6),
                    (135.81, 1.8), (123.52, 2.0), (111.22, 2.2),
                    (98.93, 2.4), (86.64, 2.6), (74.34, 2.8),
                    (62.05, 3.0)]),
    )
    table = fig.resample(
        {
            "r": pieces(page, (16, 1)),
            "g": pieces(page, (16, 0)),
            "b": pieces(page, (14, 0)),
        },
        step=0.02,
    )
    write_csv(out / "granularity_density.csv", "log_exposure", table)
    fig.overlay(qa / "granularity_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), 0.2 above D-min.
    # The figure is drawn twice in the file (25/26 and 33/34).
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(75.85, 250), (95.94, 300), (116.03, 350),
                    (136.11, 400), (156.20, 450), (176.29, 500),
                    (196.37, 550), (216.46, 600), (236.55, 650),
                    (256.64, 700)]),
        y=Axis.fit([(584.37, 0.0), (546.53, 1.0), (508.69, 2.0),
                    (470.85, 3.0), (433.01, 4.0)]),
    )
    table = fig.resample(
        {
            "r": pieces(page, 26),
            "g": pieces(page, (25, 1)),
            "b": pieces(page, (25, 0)),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: dyes, midscale neutral, minimum density.
    # The left frame edge is numbered "400" twice: by the ticks it is
    # 300 nm, and the curves start at 380 nm.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(392.23, 400), (429.06, 500), (465.90, 600),
                    (502.74, 700), (539.58, 800)]),
        y=Axis.fit([(248.37, -0.2), (229.94, 0.0), (211.51, 0.2),
                    (193.08, 0.4), (174.65, 0.6), (156.22, 0.8),
                    (137.79, 1.0), (119.36, 1.2), (100.92, 1.4),
                    (82.49, 1.6), (64.06, 1.8)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(43),
            "magenta": fig.curve(45),
            "yellow": fig.curve(44),
            "dmin": fig.curve(42),
            "midscale": fig.curve(47),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
