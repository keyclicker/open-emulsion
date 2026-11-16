"""Kodak Vision Color Print Film 2383 / 3383, publication H-1-2383.

The current sheet (H-1-2383, 2026-08) embeds its figures as ~450 px
bitmaps. The same figures (same figure ids: F002_1254AC, F010_0292AC,
F010_0293AC, F010_0294AC, F010_0295AC) are vector art in the
H-1-2383t revision of 2005-03, read here.

Curves pages are 5 and 6 of the 2005 sheet (zero-based 4 and 5).
"""

from digitize import (HAND_DRAWN, Axis, Figure, Page, qa_dir, source,
                      stock_dir, write_csv)

ID = "kodak_vision_2383"
PDF = source("h12383t_2005-03_nara.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 4)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs Status A density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(96.40, -3.0), (127.13, -2.0), (157.85, -1.0),
                    (188.65, 0.0), (219.38, 1.0), (250.11, 2.0),
                    (280.83, 3.0)]),
        y=Axis.fit([(267.06, 0.0), (236.36, 1.0), (205.54, 2.0),
                    (174.84, 3.0), (144.01, 4.0), (113.31, 5.0),
                    (82.49, 6.0)]),
    )

    # Drawing 4 holds R and the first part of G, drawing 5 the rest
    table = fig.resample(
        {
            "r": fig.curve((4, 0)),
            "g": fig.curve((4, 1), (5, 0)),
            "b": fig.curve((5, 1)),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(84.78, 1), (106.75, 2), (119.58, 3), (128.63, 4),
                    (135.70, 5), (141.55, 6), (146.36, 7), (150.60, 8),
                    (154.37, 9), (157.67, 10), (179.64, 20), (192.47, 30),
                    (201.52, 40), (208.59, 50), (214.44, 60), (219.25, 70),
                    (223.49, 80), (227.26, 90), (230.56, 100),
                    (252.54, 200), (265.36, 300), (274.41, 400),
                    (281.48, 500), (287.33, 600)], log=True),
        y=Axis.fit([(543.29, 1), (523.32, 2), (511.59, 3), (503.21, 4),
                    (496.78, 5), (491.48, 6), (487.01, 7), (483.24, 8),
                    (479.74, 9), (476.81, 10), (456.70, 20), (444.97, 30),
                    (436.73, 40), (430.30, 50), (425.00, 60), (420.53, 70),
                    (416.62, 80), (413.27, 90), (410.19, 100),
                    (390.22, 200)], log=True),
    )
    table = fig.resample(
        {
            "r": fig.curve((9, 0)),
            "g": fig.curve((9, 1)),
            "b": fig.curve((9, 2), 10),
        },
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    # ----------------------------------------------------------------
    # Diffuse rms granularity: σ_D (log axis, right) vs log H, and
    # the density curves the sheet reads it against (left axis)
    # ----------------------------------------------------------------

    log_h = Axis.fit([(349.38, 0.0), (410.90, 1.0), (472.43, 2.0),
                      (533.95, 3.0)])

    # The printed σ_D ticks are uneven (decades of 43.1 and 44.8 pt)
    sigma = Axis.fit([(267.91, 0.001), (254.65, 0.002), (246.99, 0.003),
                      (242.33, 0.004), (238.43, 0.005), (231.58, 0.007),
                      (228.77, 0.008), (226.82, 0.009), (224.86, 0.010),
                      (211.72, 0.020), (204.11, 0.030), (198.52, 0.040),
                      (194.54, 0.050), (180.11, 0.100)],
                     log=True, tolerance=HAND_DRAWN)

    fig = Figure(page, x=log_h, y=sigma)
    table = fig.resample(
        {
            "r": fig.curve(26, 28),
            "g": fig.curve(29, 31),
            "b": fig.curve(32, 34),
        },
        step=0.02,
    )
    write_csv(out / "granularity.csv", "log_exposure", table.scaled(1000))
    fig.overlay(qa / "granularity.png", table)

    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(266.98, 0.0), (220.86, 1.0), (174.74, 2.0),
                    (128.62, 3.0), (82.51, 4.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve(17, 19),
            "g": fig.curve(20, 22),
            "b": fig.curve(23, 25),
        },
        step=0.02,
    )
    write_csv(out / "granularity_density.csv", "log_exposure", table)
    fig.overlay(qa / "granularity_density.png", table)

    page = Page(PDF, 5)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), density 1.0
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(74.76, 250), (94.68, 300), (114.78, 350), (134.79, 400),
                    (154.89, 450), (174.90, 500), (194.90, 550),
                    (215.00, 600), (235.01, 650), (255.11, 700),
                    (275.21, 750)]),
        y=Axis.fit([(219.00, -3.0), (181.29, -2.0), (143.35, -1.0),
                    (105.53, 0.0), (67.49, 1.0)]),
    )

    # File order is: UV branch, red band, UV branch, green band, blue.
    # The UV branches (370-400 nm) carry no label: each is taken as
    # the head of the band that follows it in the file.
    table = fig.resample(
        {
            "r": fig.curve((5, 0), (5, 1)),
            "g": fig.curve((5, 2), (6, 0), (6, 1)),
            "b": fig.curve((6, 2), 7),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: three dyes and their visual neutral.
    # No D-min curve in this figure.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(357.70, 250), (376.07, 300), (394.44, 350),
                    (412.90, 400), (431.27, 450), (449.73, 500),
                    (468.18, 550), (486.56, 600), (505.01, 650),
                    (523.39, 700), (541.93, 750)]),
        y=Axis.fit([(246.07, 0.0), (219.85, 0.2), (193.50, 0.4),
                    (167.14, 0.6), (140.91, 0.8), (114.56, 1.0),
                    (88.20, 1.2), (61.71, 1.4)]),
    )

    # Drawing 17 opens with the red end of the magenta curve
    table = fig.resample(
        {
            "cyan": fig.curve(15),
            "magenta": fig.curve(16, (17, 0)),
            "yellow": fig.curve((17, 1)),
            "midscale": fig.curve(18, 19),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
