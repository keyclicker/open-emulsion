"""Kodak Vision2 250D Color Negative Film 5205 / 7205, H-1-5205t.

Discontinued film. Read from the 2004-08 revision (TI2631.fm), vector
art: sensitometry and MTF on page 3, spectral sensitivity and dye
density on page 4. The granularity figure (page 4) tells its six
curves apart by dash pattern only, without a legend: left out.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_cine import camera_stops, pieces

ID = "kodak_vision2_250d_5205"
PDF = source("h15205t_2004-08_filmdoc_5205-Vision2-250D-tech.pdf")


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)
    page = Page(PDF, 2)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs Status M density.
    # B is a 40-chord polyline; G and R have 6 and 7 chords only.
    # ----------------------------------------------------------------

    log_h = Axis.fit([(388.76, -4.0), (419.30, -3.2), (465.40, -2.0),
                      (503.84, -1.0), (534.57, -0.2)])
    camera_stops(
        log_h,
        [(373.37, -10), (396.30, -8), (419.33, -6), (442.45, -4),
         (465.48, -2), (488.51, 0), (511.54, 2), (534.56, 4), (557.73, 6)],
    )

    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(279.28, 0.0), (218.14, 1.0), (156.55, 2.0),
                    (94.80, 3.0)]),
    )
    table = fig.resample(
        {
            "r": pieces(page, (5, 2)),
            "g": pieces(page, (5, 1)),
            "b": pieces(page, (5, 0)),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, 1-1000 cycles/mm vs response 1-1000 %
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(359.78, 1), (380.00, 2), (391.80, 3), (400.22, 4),
                    (406.73, 5), (412.11, 6), (416.63, 7), (420.53, 8),
                    (423.92, 9), (427.04, 10), (447.35, 20), (459.16, 30),
                    (467.58, 40), (474.09, 50), (479.47, 60), (483.98, 70),
                    (487.89, 80), (491.27, 90), (494.40, 100),
                    (514.71, 200), (526.51, 300), (534.93, 400),
                    (541.44, 500), (546.82, 600), (551.34, 700),
                    (555.24, 800), (558.63, 900), (561.84, 1000)], log=True),
        y=Axis.fit([(546.97, 1), (531.68, 2), (522.75, 3), (516.37, 4),
                    (511.38, 5), (507.34, 6), (503.94, 7), (500.97, 8),
                    (498.31, 9), (495.97, 10), (480.67, 20), (471.64, 30),
                    (465.26, 40), (460.27, 50), (456.23, 60), (452.83, 70),
                    (449.86, 80), (447.31, 90), (444.97, 100),
                    (429.56, 200), (420.53, 300), (414.15, 400),
                    (409.27, 500), (405.23, 600), (401.72, 700),
                    (398.85, 800), (396.20, 900), (393.75, 1000)], log=True),
    )
    table = fig.resample(
        {
            "r": pieces(page, (10, 2), 11),
            "g": pieces(page, (10, 1)),
            "b": pieces(page, (10, 0)),
        },
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    page = Page(PDF, 3)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), 0.2 above D-min
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(74.36, 250), (94.37, 300), (114.38, 350),
                    (134.47, 400), (154.48, 450), (174.58, 500),
                    (194.59, 550), (214.68, 600), (234.69, 650),
                    (254.79, 700), (274.88, 750)]),
        y=Axis.fit([(588.01, 0.0), (550.26, 1.0), (512.41, 2.0),
                    (474.46, 3.0), (436.52, 4.0)]),
    )

    # Drawing 34 opens with the red end of the green curve
    table = fig.resample(
        {
            "r": pieces(page, (34, 1)),
            "g": pieces(page, (33, 1), (34, 0)),
            "b": pieces(page, (33, 0)),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: dyes, midscale neutral, minimum density.
    # The dye curves carry no names: told apart by their peaks. Each
    # has a short tail piece (49, 52, 55) up to the frame at 800 nm.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(357.34, 300), (375.74, 350), (394.14, 400),
                    (412.62, 450), (431.02, 500), (449.50, 550),
                    (467.99, 600), (486.39, 650), (504.87, 700),
                    (523.27, 750), (541.84, 800)]),
        y=Axis.fit([(277.78, -0.2), (259.46, 0.0), (241.01, 0.2),
                    (222.56, 0.4), (204.11, 0.6), (185.72, 0.8),
                    (167.33, 1.0), (148.88, 1.2), (130.43, 1.4),
                    (111.98, 1.6), (93.39, 1.8)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(54, 55),
            "magenta": fig.curve(51, 52),
            "yellow": fig.curve(48, 49),
            "dmin": fig.curve(57),
            "midscale": fig.curve(58),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
