"""Kodak Vision3 50D Color Negative Film 5203 / 7203, H-1-5203.

The current sheet (H-1-5203, 2026-03) embeds its figures as bitmaps.
The H-1-5203t revision of 2015-07 has them as vector art, read here:
MTF on page 3, granularity, sensitometry and spectral sensitivity on
page 4, dye density on page 5.
"""

from digitize import (Axis, Figure, Page, camera_stops, qa_dir, source,
                      stock_dir, write_csv)

ID = "kodak_vision3_50d_5203"
PDF = source(
    "h15203t_2015-07_VISION3-50D-Color-Negative-Film-7203-TECHNICAL-DATA.pdf"
)


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    # The grid runs 1 to 700 cycles/mm. The printed numbers sit where
    # the 1-600 grid of the other sheets would be: the lines count.
    page = Page(PDF, 2)
    fig = Figure(
        page,
        x=Axis.fit([(360.68, 1), (382.08, 2), (394.62, 3), (403.53, 4),
                    (410.42, 5), (416.07, 6), (420.80, 7), (424.93, 8),
                    (428.60, 9), (431.86, 10), (453.26, 20), (465.80, 30),
                    (474.71, 40), (481.60, 50), (487.25, 60), (491.97, 70),
                    (496.11, 80), (499.78, 90), (503.04, 100),
                    (524.44, 200), (536.98, 300), (545.89, 400),
                    (552.78, 500), (558.43, 600), (563.16, 700)], log=True),
        y=Axis.fit([(489.90, 1), (469.91, 2), (458.21, 3), (449.92, 4),
                    (443.44, 5), (438.22, 6), (433.76, 7), (429.86, 8),
                    (426.45, 9), (423.45, 10), (403.46, 20), (391.76, 30),
                    (383.40, 40), (377.00, 50), (371.70, 60), (367.25, 70),
                    (363.41, 80), (360.00, 90), (357.01, 100),
                    (336.93, 200)], log=True),
    )
    table = fig.resample(
        {"r": fig.curve(47), "g": fig.curve(45), "b": fig.curve(46)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    page = Page(PDF, 3)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs Status M density.
    # The log H axis has three ticks: both frame edges and stop 0.
    # ----------------------------------------------------------------

    log_h = Axis.fit([(356.16, -3.03), (448.36, -0.515), (540.72, 2.006)])
    camera_stops(
        log_h,
        [(356.14, -8), (367.64, -7), (379.18, -6), (390.73, -5),
         (402.23, -4), (413.77, -3), (425.32, -2), (436.82, -1),
         (448.37, 0), (459.87, 1), (471.41, 2), (482.96, 3), (494.46, 4),
         (506.01, 5), (517.55, 6), (529.05, 7), (540.60, 8)],
    )

    # Density ticks at 1.0 and 2.0 plus the frame bottom (0.0). The
    # frame top, labelled 3.0, lies at 2.97 on their scale: left out.
    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(306.80, 0.0), (244.71, 1.0), (182.55, 2.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(74), "g": fig.curve(75), "b": fig.curve(76)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Diffuse rms granularity: σ_D (log axis, right) vs log relative
    # exposure, and the density curves it is read against
    # ----------------------------------------------------------------

    log_rel = Axis.fit([(66.81, 0.0), (103.73, 1.0), (140.65, 2.0),
                        (177.63, 3.0), (214.55, 4.0), (251.47, 5.0)])

    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(341.54, 0.001), (324.07, 0.002), (313.85, 0.003),
                    (306.60, 0.004), (300.97, 0.005), (296.38, 0.006),
                    (292.49, 0.007), (289.13, 0.008), (286.16, 0.009),
                    (283.51, 0.01), (266.04, 0.02), (255.82, 0.03),
                    (248.57, 0.04), (242.94, 0.05), (225.48, 0.10)], log=True),
    )
    table = fig.resample(
        {"r": fig.curve(46), "g": fig.curve(47), "b": fig.curve(48)},
        step=0.02,
    )
    write_csv(out / "granularity.csv", "log_exposure", table.scaled(1000))
    fig.overlay(qa / "granularity.png", table)

    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(341.55, 0.0), (329.25, 0.2), (316.95, 0.4),
                    (304.65, 0.6), (292.35, 0.8), (280.04, 1.0),
                    (267.74, 1.2), (255.44, 1.4), (243.14, 1.6),
                    (230.90, 1.8), (218.60, 2.0), (206.29, 2.2),
                    (193.99, 2.4), (181.69, 2.6), (169.39, 2.8),
                    (157.09, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(50), "g": fig.curve(49), "b": fig.curve(51)},
        step=0.02,
    )
    write_csv(out / "granularity_density.csv", "log_exposure", table)
    fig.overlay(qa / "granularity_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), 0.2 above D-min
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(352.66, 250), (372.71, 300), (392.76, 350),
                    (412.84, 400), (432.89, 450), (452.94, 500),
                    (473.02, 550), (493.07, 600), (513.16, 650),
                    (533.20, 700), (553.25, 750)]),
        y=Axis.fit([(665.67, 0.0), (627.83, 1.0), (589.94, 2.0),
                    (552.10, 3.0), (514.27, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(92), "g": fig.curve(91), "b": fig.curve(93)},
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
        x=Axis.fit([(81.35, 400), (104.44, 450), (127.47, 500),
                    (150.50, 550), (173.58, 600), (196.62, 650),
                    (219.70, 700), (242.73, 750), (265.76, 800)]),
        y=Axis.fit([(357.22, -0.2), (338.82, 0.0), (320.36, 0.2),
                    (301.90, 0.4), (283.50, 0.6), (265.04, 0.8),
                    (246.64, 1.0), (228.18, 1.2), (209.72, 1.4),
                    (191.32, 1.6), (172.86, 1.8)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(29),
            "magenta": fig.curve(30),
            "yellow": fig.curve(31),
            "dmin": fig.curve(32),
            "midscale": fig.curve(33),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
