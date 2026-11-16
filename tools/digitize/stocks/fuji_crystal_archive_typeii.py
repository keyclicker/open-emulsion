"""Fujicolor Crystal Archive Paper Type II, Ref. No. AF3-190U2
(Fujifilm North America, PDF of 2012-08).

The bulletin prints no characteristic curves. Its two figures are
colour scans embedded as images (about 0.75 nm per pixel, strokes
3 px wide), traced by hue. The grid is hand-drawn: wavelength axes are
least-squares fits through the four 100 nm lines.
"""

import numpy as np
from PIL import Image

from digitize import (Axis, Page, RasterFigure, qa_dir, source, stock_dir,
                      write_csv)

from stocks._helpers_print import (colour_masks, embedded_image, fit_traced,
                                   foreign_ink, overlay_dark, trace_mask)

ID = "fuji_crystal_archive_typeii"
PDF = source("fuji_af3-190u2_crystal_archive_typeii.pdf")

# Image objects on page 4. The sensitivity figure is stored as two
# strips, upper and lower half.
DYE_XREF = 13
SENSITIVITY_XREFS = (11, 12)


def main() -> None:
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10, relative. "0.0" is printed at the
    # bottom of the frame and a 1.0 bracket spans the two grid lines
    # above it.
    # ----------------------------------------------------------------

    strips = [np.asarray(embedded_image(page, xref))
              for xref in SENSITIVITY_XREFS]
    image = Image.fromarray(np.vstack(strips))
    raster = RasterFigure(
        image,
        x=fit_traced([(101.05, 400), (230.50, 500), (360.50, 600),
                      (487.90, 700)]),
        y=Axis.fit([(390.11, 0.0), (266.50, 1.0), (143.50, 2.0)]),
    )
    table = raster.resample(
        _trace(image, {"r": "red", "g": "green", "b": "blue"},
               box=(71, 19, 520, 389)),
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    overlay_dark(raster, qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: reflection density, each dye peaking
    # at 1.0
    # ----------------------------------------------------------------

    image = embedded_image(page, DYE_XREF)
    raster = RasterFigure(
        image,
        x=fit_traced([(95.50, 400), (233.96, 500), (375.50, 600),
                      (515.86, 700)]),
        y=Axis.fit([(366.50, 0.0), (228.22, 0.5), (89.11, 1.0)]),
    )
    table = raster.resample(
        _trace(image, {"cyan": "cyan", "magenta": "magenta",
                       "yellow": "yellow"},
               box=(64, 23, 547, 366)),
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    overlay_dark(raster, qa / "dye_density.png", table)


def _trace(image: Image.Image, colours: dict[str, str],
           box: tuple[int, int, int, int]) -> dict[str, list[np.ndarray]]:
    """Trace each named curve by its plot colour inside the frame.

    A curve passing under another one is bridged for up to 12 px
    (9 nm).
    """
    masks = colour_masks(image, tuple(colours.values()))
    return {
        name: trace_mask(masks[colour], foreign_ink(image, colour), box,
                         bridge=12)
        for name, colour in colours.items()
    }


if __name__ == "__main__":
    main()
