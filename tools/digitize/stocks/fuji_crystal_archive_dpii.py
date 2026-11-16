"""Fujicolor Crystal Archive Digital Paper Type DPII.

Two official bulletins:

- AF3-0212E5 (Fujifilm Europe, 2022-02), the current revision. It has
  no characteristic curves and its figures are chart images: the
  spectral dye densities are traced from it by colour.
- AF3-212E (Fujifilm Tokyo, printed 2005-10), the first edition.
  Characteristic and spectral-sensitivity curves are vector art there
  (hand-drawn Béziers over a hand-drawn grid).
"""

import numpy as np

from digitize import (Axis, Figure, Page, RasterFigure, qa_dir, source,
                      stock_dir, write_csv)

from stocks._helpers_print import (colour_masks, embedded_image, fit_traced,
                                   foreign_ink, overlay_dark, trace_mask)

ID = "fuji_crystal_archive_dpii"
PDF_2022 = source("fuji_af3-0212e5_crystal_archive_dpii.pdf")
PDF_2005 = source("fuji_af3-212e_2005_crystal_archive_dpii.pdf")

# Image object of the dye-density chart on page 4 of the 2022 bulletin
DYE_CHART_XREF = 41


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)
    page = Page(PDF_2005, 3)

    # ----------------------------------------------------------------
    # Characteristic curves (2005): relative log H vs Status A
    # reflection density, laser exposure. No numbers on the x axis,
    # only a 0.5 bracket between two grid lines: 0.0 is put on the
    # left edge of the frame. G is drawn only above D = 0.76; the
    # solid R path also carries its legend sample, cut off by clip_x.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(81.28, 0.0), (103.95, 0.5), (126.63, 1.0),
                    (149.30, 1.5), (171.97, 2.0), (194.65, 2.5),
                    (217.32, 3.0), (239.99, 3.5), (262.67, 4.0),
                    (285.34, 4.5)]),
        y=Axis.fit([(551.49, 0.0), (528.83, 0.5), (506.16, 1.0),
                    (483.50, 1.5), (460.83, 2.0), (438.17, 2.5),
                    (415.51, 3.0), (392.84, 3.5), (370.18, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(21, clip_x=(0.9, 3.1)), "g": fig.curve(20),
         "b": fig.curve(19)},
        step=0.02,
    )

    # Below D = 0.76 the dash-dot G curve is not drawn: it runs under
    # the B curve, whose path it shares from there up to D = 2.08.
    # Hidden is not missing: G takes B's values there.
    hidden = np.isnan(table.columns["g"]) & (table.x < 2.0)
    table.columns["g"][hidden] = table.columns["b"][hidden]

    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity (2005): log10, relative. The ordinate has
    # no numbers either, only a 1.0 bracket between two grid lines:
    # 0.0 is put on the lowest grid line. One path holds the three
    # curves as subpaths, in the order blue, green, red.
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=fit_traced([(346.94, 400), (404.55, 500), (461.89, 600),
                      (518.68, 700)]),
        y=Axis.fit([(493.73, 0.0), (437.36, 1.0), (381.00, 2.0)]),
    )
    blue, green, red = fig.curve(31)
    table = fig.resample({"r": [red], "g": [green], "b": [blue]}, step=2)
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density (2022): a 715 x 495 px chart, one colour
    # per dye. Axis and grid lines are one pixel wide; + 0.5 puts the
    # ticks on pixel centres. A dye passing under another one is
    # bridged for up to 24 px (14 nm); yellow disappears under magenta
    # beyond 650 nm and stops there.
    # ----------------------------------------------------------------

    image = embedded_image(Page(PDF_2022, 3), DYE_CHART_XREF)
    raster = RasterFigure(
        image,
        x=Axis.fit([(53.5, 400), (227.5, 500), (401.5, 600), (575.5, 700),
                    (662.5, 750)]),
        y=Axis.fit([(442.5, 0.0), (284.5, 0.5), (126.5, 1.0)]),
    )
    masks = colour_masks(image, ("cyan", "magenta", "yellow"))
    box = (54, 66, 662, 442)  # inside the frame, above the axis line

    curves = {
        name: trace_mask(mask, foreign_ink(image, name), box, bridge=24)
        for name, mask in masks.items()
    }

    table = raster.resample(curves, step=2)
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    overlay_dark(raster, qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
