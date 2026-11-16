"""Kodak Vision3 200T Color Negative Film 5213 / 7213, H-1-5213.

The current sheet (H-1-5213, 2026-03) embeds its figures as bitmaps.
The H-1-5213t revision of 2015-07 has them as vector art, read here:
MTF on page 3, granularity, sensitometry and spectral sensitivity on
page 4, dye density on page 5.
"""

from digitize import (Axis, Figure, Page, camera_stops, qa_dir, source,
                      stock_dir, write_csv)

ID = "kodak_vision3_200t_5213"
PDF = source(
    "h15213t_2015-07_VISION3-200T-Color-Negative-Film-7213-TECHNICAL-DATA.pdf"
)


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    page = Page(PDF, 2)
    fig = Figure(
        page,
        x=Axis.fit([(360.71, 1), (382.64, 2), (395.47, 3), (404.57, 4),
                    (411.65, 5), (417.44, 6), (422.29, 7), (426.54, 8),
                    (430.27, 9), (433.58, 10), (455.55, 20), (468.38, 30),
                    (477.48, 40), (484.52, 50), (490.31, 60), (495.21, 70),
                    (499.41, 80), (503.14, 90), (506.50, 100),
                    (528.42, 200), (541.25, 300), (550.39, 400),
                    (557.44, 500), (563.24, 600)], log=True),
        y=Axis.fit([(516.43, 1), (496.37, 2), (484.65, 3), (476.31, 4),
                    (469.83, 5), (464.59, 6), (460.11, 7), (456.25, 8),
                    (452.87, 9), (449.77, 10), (429.71, 20), (417.99, 30),
                    (409.65, 40), (403.24, 50), (397.93, 60), (393.45, 70),
                    (389.59, 80), (386.21, 90), (383.18, 100),
                    (363.05, 200)], log=True),
    )

    # Unlike the 500T sheet, red is the lowest curve here
    table = fig.resample(
        {"r": fig.curve(51), "g": fig.curve(50), "b": fig.curve(49)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    page = Page(PDF, 3)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs Status M density.
    # The log H axis has three ticks: both frame edges and stop 0.
    # ----------------------------------------------------------------

    log_h = Axis.fit([(357.51, -3.684), (449.78, -1.284), (542.09, 1.116)])
    camera_stops(
        log_h,
        [(357.51, -8), (369.05, -7), (380.56, -6), (392.12, -5),
         (403.64, -4), (415.20, -3), (426.71, -2), (438.27, -1),
         (449.78, 0), (461.34, 1), (472.86, 2), (484.37, 3), (495.93, 4),
         (507.49, 5), (519.00, 6), (530.56, 7), (542.09, 8)],
    )

    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(304.92, 0.0), (243.43, 1.0), (181.94, 2.0),
                    (120.38, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(62), "g": fig.curve(63), "b": fig.curve(64)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Diffuse rms granularity: σ_D (log axis, right) vs log relative
    # exposure, and the density curves it is read against
    # ----------------------------------------------------------------

    log_rel = Axis.fit([(68.45, 0.0), (105.37, 1.0), (142.15, 2.0),
                        (178.97, 3.0), (215.75, 4.0), (252.90, 5.0)])

    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(337.41, 0.001), (319.96, 0.002), (309.79, 0.003),
                    (302.55, 0.004), (296.93, 0.005), (292.35, 0.006),
                    (288.48, 0.007), (285.10, 0.008), (282.18, 0.009),
                    (279.52, 0.01), (262.10, 0.02), (251.90, 0.03),
                    (244.66, 0.04), (239.07, 0.05), (221.63, 0.10)], log=True),
    )
    table = fig.resample(
        {"r": fig.curve(3), "g": fig.curve(56), "b": fig.curve(57)},
        step=0.02,
    )
    write_csv(out / "granularity.csv", "log_exposure", table.scaled(1000))
    fig.overlay(qa / "granularity.png", table)

    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(337.41, 0.0), (325.13, 0.2), (312.85, 0.4),
                    (300.63, 0.6), (288.35, 0.8), (276.07, 1.0),
                    (263.79, 1.2), (251.51, 1.4), (239.30, 1.6),
                    (227.02, 1.8), (214.74, 2.0), (202.46, 2.2),
                    (190.18, 2.4), (177.96, 2.6), (165.69, 2.8),
                    (153.41, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(58), "g": fig.curve(59), "b": fig.curve(60)},
        step=0.02,
    )
    write_csv(out / "granularity_density.csv", "log_exposure", table)
    fig.overlay(qa / "granularity_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), 0.2 above D-min
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(351.13, 250), (371.19, 300), (391.25, 350),
                    (411.31, 400), (431.36, 450), (451.42, 500),
                    (471.44, 550), (491.50, 600), (511.56, 650),
                    (531.62, 700), (551.67, 750)]),
        y=Axis.fit([(664.02, 0.0), (626.17, 1.0), (588.28, 2.0),
                    (550.43, 3.0), (512.58, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(102), "g": fig.curve(100), "b": fig.curve(101)},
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
        x=Axis.fit([(77.90, 400), (100.96, 450), (123.96, 500),
                    (147.02, 550), (170.07, 600), (193.08, 650),
                    (216.13, 700), (239.14, 750), (262.19, 800)]),
        y=Axis.fit([(356.34, -0.2), (337.90, 0.0), (319.46, 0.2),
                    (301.01, 0.4), (282.57, 0.6), (264.13, 0.8),
                    (245.68, 1.0), (227.24, 1.2), (208.79, 1.4),
                    (190.35, 1.6), (171.91, 1.8)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(31),
            "magenta": fig.curve(32),
            "yellow": fig.curve(30),
            "dmin": fig.curve(29),
            "midscale": fig.curve(28),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
