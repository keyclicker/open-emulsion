"""Kodak Vision3 500T Color Negative Film 5219 / 7219, H-1-5219.

The current sheet (H-1-5219, 2026-03) embeds its figures as bitmaps.
The same figures (ids TI2647B, C, D, E, F) are vector art in the
H-1-5219t revision of 2015-07, read here: MTF on page 3, granularity,
sensitometry and spectral sensitivity on page 4, dye density on
page 5.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_cine import camera_stops, fit_axis, pieces, scaled

ID = "kodak_vision3_500t_5219"
PDF = source(
    "h15219t_2015-07_VISION3-500T-Color-Negative-Film-7219-TECHNICAL-DATA.pdf"
)


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    page = Page(PDF, 2)
    fig = Figure(
        page,
        x=Axis.fit([(362.59, 1), (384.55, 2), (397.38, 3), (406.46, 4),
                    (413.53, 5), (419.34, 6), (424.21, 7), (428.42, 8),
                    (432.17, 9), (435.49, 10), (457.45, 20), (470.28, 30),
                    (479.36, 40), (486.43, 50), (492.24, 60), (497.11, 70),
                    (501.32, 80), (505.07, 90), (508.39, 100),
                    (530.35, 200), (543.18, 300), (552.27, 400),
                    (559.33, 500), (565.15, 600)], log=True),
        y=Axis.fit([(489.82, 1), (469.81, 2), (458.12, 3), (449.80, 4),
                    (443.34, 5), (438.11, 6), (433.64, 7), (429.79, 8),
                    (426.35, 9), (423.33, 10), (403.32, 20), (391.63, 30),
                    (383.31, 40), (376.85, 50), (371.62, 60), (367.15, 70),
                    (363.30, 80), (359.86, 90), (356.84, 100),
                    (336.83, 200)], log=True),
    )
    table = fig.resample(
        {"r": fig.curve(44), "g": fig.curve(45), "b": fig.curve(46)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    page = Page(PDF, 3)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs density
    # ----------------------------------------------------------------

    # The four inner log H ticks are unevenly placed (35.3 to 40.5 pt
    # per decade) while the camera-stop ticks are exactly uniform:
    # the axis is the least-squares line through all six log H ticks.
    log_h = fit_axis(
        [(353.63, -4.0), (390.14, -3.0), (425.48, -2.0), (461.97, -1.0),
         (502.51, 0.0), (538.15, 1.0)],
        tolerance=0.011,
    )
    camera_stops(
        log_h,
        [(353.63, -8), (365.13, -7), (376.67, -6), (388.22, -5),
         (399.76, -4), (411.31, -3), (422.80, -2), (434.35, -1),
         (445.89, 0), (457.44, 1), (468.98, 2), (480.48, 3), (492.02, 4),
         (503.56, 5), (515.11, 6), (526.65, 7), (538.15, 8)],
    )

    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(306.79, 0.0), (245.29, 1.0), (183.80, 2.0),
                    (122.30, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(95), "g": fig.curve(93), "b": fig.curve(94)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Diffuse rms granularity: σ_D (log axis, right) vs log relative
    # exposure, and the density curves it is read against
    # ----------------------------------------------------------------

    log_rel = Axis.fit([(66.80, 0.0), (103.61, 1.0), (140.41, 2.0),
                        (177.27, 3.0), (214.08, 4.0), (250.89, 5.0)])

    # Each σ_D tick is a pair of lines 0.45 pt apart: their centres
    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(345.02, 0.001), (327.59, 0.002), (317.41, 0.003),
                    (310.22, 0.004), (304.58, 0.005), (299.98, 0.006),
                    (296.16, 0.007), (292.79, 0.008), (289.81, 0.009),
                    (287.15, 0.01), (269.78, 0.02), (259.61, 0.03),
                    (252.35, 0.04), (246.78, 0.05), (229.34, 0.10)],
                   log=True),
    )
    table = fig.resample(
        {
            "r": pieces(page, (49, 1)),
            "g": pieces(page, (49, 0)),
            "b": pieces(page, 48),
        },
        step=0.02,
    )
    write_csv(out / "granularity.csv", "log_exposure", scaled(table, 1000))
    fig.overlay(qa / "granularity.png", table)

    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(345.05, 0.0), (332.80, 0.2), (320.55, 0.4),
                    (308.31, 0.6), (295.99, 0.8), (283.74, 1.0),
                    (271.50, 1.2), (259.25, 1.4), (247.00, 1.6),
                    (234.75, 1.8), (222.50, 2.0), (210.26, 2.2),
                    (197.94, 2.4), (185.70, 2.6), (173.45, 2.8),
                    (161.20, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(47), "g": fig.curve(46), "b": fig.curve(45)},
        step=0.02,
    )
    write_csv(out / "granularity_density.csv", "log_exposure", table)
    fig.overlay(qa / "granularity_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), 0.2 above D-min
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(352.65, 250), (372.70, 300), (392.74, 350),
                    (412.79, 400), (432.84, 450), (452.92, 500),
                    (472.97, 550), (493.01, 600), (513.06, 650),
                    (533.11, 700), (553.15, 750)]),
        y=Axis.fit([(669.79, 0.0), (631.92, 1.0), (594.09, 2.0),
                    (556.21, 3.0), (518.34, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(112), "g": fig.curve(111), "b": fig.curve(110)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: dyes, midscale neutral, minimum density
    # ----------------------------------------------------------------

    page = Page(PDF, 4)
    fig = Figure(
        page,
        x=Axis.fit([(81.57, 400), (104.57, 450), (127.62, 500),
                    (150.67, 550), (173.73, 600), (196.78, 650),
                    (219.78, 700), (242.84, 750), (265.89, 800)]),
        y=Axis.fit([(339.93, -0.2), (321.52, 0.0), (303.03, 0.2),
                    (284.62, 0.4), (266.14, 0.6), (247.72, 0.8),
                    (229.24, 1.0), (210.82, 1.2), (192.34, 1.4),
                    (173.93, 1.6), (155.45, 1.8)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(30),
            "magenta": fig.curve(29),
            "yellow": fig.curve(28),
            "dmin": fig.curve(32),
            "midscale": fig.curve(31),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
