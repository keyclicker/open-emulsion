"""Vector figures: curves read as the paths the publisher plotted."""

from __future__ import annotations

import io
import math
from pathlib import Path

import numpy as np
import pymupdf
from PIL import Image

from .axes import Axis
from .plot import EVERY, OTHER, PALETTE, RIM, Curve, Plot, runs
from .table import Table

# A drawing index, or `(drawing, subpath)`
Ref = int | tuple[int, int]

# Overlay dots, in points: radius of the core, width of the rim
DOT_RADIUS = 0.55
DOT_RIM = 0.15

# `Page.ticks`: how far off axis a segment may run, the shortest one
# listed, and the widest filled rectangle that is still a line
STRAIGHT = 0.02
SHORTEST = 0.5
HAIRLINE = 2.5


# --------------------------------------------------------------------
# Pages
# --------------------------------------------------------------------


class Page:
    """One PDF page, upright: its drawings and its text labels.

    A page that carries /Rotate is derotated in memory, so drawings,
    labels and renders share the frame you see in a viewer.
    """

    def __init__(self, pdf: Path, number: int):
        """`number` is zero-based."""
        self.pdf = Path(pdf)
        self.number = number
        self.doc, self.page = _upright(self.pdf, number)
        self.drawings = self.page.get_drawings()

    def dump(self, min_items: int = 1, clip=None) -> None:
        """Print every drawing and text label, to locate a figure.

        `clip` = (x0, y0, x1, y1) limits the listing to one figure.
        """
        box = pymupdf.Rect(clip) if clip else self.page.rect

        print(f"# drawings on page {self.number} of {self.pdf.name}")
        for index, drawing in enumerate(self.drawings):
            rect = drawing["rect"]
            if len(drawing["items"]) < min_items or not _touches(box, rect):
                continue

            kinds: dict[str, int] = {}
            for item in drawing["items"]:
                kinds[item[0]] = kinds.get(item[0], 0) + 1

            colour = drawing.get("color") or drawing.get("fill")
            colour = tuple(round(c, 2) for c in colour) if colour else None
            print(
                f"{index:4d} {drawing['type']:2s} bbox=({rect.x0:.1f},"
                f"{rect.y0:.1f},{rect.x1:.1f},{rect.y1:.1f}) "
                f"w={drawing.get('width')} dash={drawing.get('dashes')!r} "
                f"colour={colour} {kinds}"
            )

        print("# labels (centre x, centre y, text)")
        words = self.page.get_text("words", clip=box)
        for x0, y0, x1, y1, text, *_ in words:
            print(f"  ({(x0 + x1) / 2:.1f}, {(y0 + y1) / 2:.1f}) {text!r}")

    def ticks(self, clip=None) -> None:
        """Print the axis-parallel segments of a region: tick candidates.

        Tick marks, grid lines and frame edges, as the x of every
        vertical and the y of every horizontal segment, with its
        extent and drawing index. A grid drawn as thin filled
        rectangles is listed by the centre lines.

        `clip` = (x0, y0, x1, y1) limits the listing to one figure.
        """
        box = pymupdf.Rect(clip) if clip else self.page.rect
        vertical, horizontal = [], []

        for index, drawing in enumerate(self.drawings):
            if not _touches(box, drawing["rect"]):
                continue

            for (ax, ay), (bx, by) in _segments(drawing):
                if abs(ax - bx) < STRAIGHT and abs(ay - by) > SHORTEST:
                    vertical.append((ax, min(ay, by), max(ay, by), index))
                elif abs(ay - by) < STRAIGHT and abs(ax - bx) > SHORTEST:
                    horizontal.append((ay, min(ax, bx), max(ax, bx), index))

        for title, lines in (("vertical: x (y0..y1)", vertical),
                             ("horizontal: y (x0..x1)", horizontal)):
            print(f"# {title} drawing")
            for at, lo, hi, index in sorted(lines):
                print(f"  {at:8.2f} ({lo:.1f}..{hi:.1f}) {index}")

    def polylines(self, index: int, flatness: int = 24) -> Curve:
        """Subpaths of one drawing as dense `(n, 2)` polylines.

        Béziers are flattened into `flatness` chords each.
        """
        subpaths: list[list[tuple[float, float]]] = []

        def extend(points: list[tuple[float, float]]) -> None:
            joins = subpaths and math.dist(subpaths[-1][-1], points[0]) < 1e-3
            if joins:
                subpaths[-1].extend(points[1:])
            else:
                subpaths.append(list(points))

        for item in self.drawings[index]["items"]:
            kind = item[0]
            if kind == "l":
                extend([tuple(item[1]), tuple(item[2])])
            elif kind == "c":
                extend(_bezier(*(tuple(p) for p in item[1:5]), flatness))
            elif kind == "re":
                r = item[1]
                extend([(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1),
                        (r.x0, r.y1), (r.x0, r.y0)])
            elif kind == "qu":
                q = item[1]
                extend([tuple(q.ul), tuple(q.ur), tuple(q.lr),
                        tuple(q.ll), tuple(q.ul)])

        return [np.array(path, dtype=float) for path in subpaths]

    def render(self, clip, zoom: float = 4.0) -> Image.Image:
        """Rasterize a region of the page (72·zoom dpi)."""
        pixmap = self.page.get_pixmap(
            matrix=pymupdf.Matrix(zoom, zoom), clip=pymupdf.Rect(clip)
        )
        return Image.frombytes("RGB", (pixmap.width, pixmap.height),
                               pixmap.samples)

    def image(self, xref: int) -> Image.Image:
        """An image object of the PDF at its stored resolution.

        Tracing the stored pixels avoids resampling a bitmap figure a
        second time through `render`.
        """
        data = self.doc.extract_image(xref)
        return Image.open(io.BytesIO(data["image"])).convert("RGB")


def _upright(pdf: Path, number: int):
    """Open a PDF and return `(document, page)` with /Rotate baked in.

    PyMuPDF reads drawings in unrotated coordinates but renders the
    rotated page. The crop box is widened to the media box first:
    with a crop box set, `remove_rotation` shifts the content partly
    off the page.
    """
    doc = pymupdf.open(pdf)
    page = doc[number]

    if page.rotation:
        page.set_cropbox(page.mediabox)
        page.remove_rotation()

    return doc, page


def _touches(box, rect) -> bool:
    """Whether a drawing's bbox reaches into `box`.

    Unlike `Rect.intersects`, true for a bbox without area: a single
    straight line, which is what most tick marks are.
    """
    return (rect.x0 <= box.x1 and rect.x1 >= box.x0
            and rect.y0 <= box.y1 and rect.y1 >= box.y0)


def _segments(drawing: dict):
    """Straight segments of a drawing, as pairs of `(x, y)` points.

    A stroked rectangle gives its four sides, a filled hairline its
    centre line.
    """
    filled = drawing["type"] == "f"

    for item in drawing["items"]:
        if item[0] == "l":
            yield tuple(item[1]), tuple(item[2])

        elif item[0] == "re" and not filled:
            yield from _sides(item[1])

        elif item[0] == "re" and min(item[1].width,
                                     item[1].height) < HAIRLINE:
            yield _centre_line(item[1])


def _sides(r) -> list[tuple]:
    """The four sides of a rectangle."""
    corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)]
    return list(zip(corners, corners[1:] + corners[:1]))


def _centre_line(r) -> tuple:
    """The long axis of a thin rectangle."""
    cx, cy = (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2
    if r.width < r.height:
        return (cx, r.y0), (cx, r.y1)

    return (r.x0, cy), (r.x1, cy)


def _bezier(p0, p1, p2, p3, chords: int) -> list[tuple[float, float]]:
    """Cubic Bézier → `chords + 1` points."""
    t = np.linspace(0.0, 1.0, chords + 1)[:, None]
    points = (
        (1 - t) ** 3 * np.array(p0)
        + 3 * (1 - t) ** 2 * t * np.array(p1)
        + 3 * (1 - t) * t**2 * np.array(p2)
        + t**3 * np.array(p3)
    )
    return [tuple(p) for p in points]


# --------------------------------------------------------------------
# Figures
# --------------------------------------------------------------------


class Figure(Plot):
    """A calibrated plot on a vector page."""

    def __init__(self, page: Page, x: Axis, y: Axis):
        """Axes map PDF points on `page` to values."""
        super().__init__(x, y)
        self.page = page

    def curve(self, *refs: Ref, clip_x=None) -> Curve:
        """Polylines (plot space) of the drawings that form one curve.

        Args:
            *refs: What the curve is made of, in file order. An index
                takes every subpath of that drawing; `(drawing,
                subpath)` takes one, for a drawing that holds several
                curves or a piece of the next one.
            clip_x: `(lo, hi)` in axis values. Everything outside is
                dropped, e.g. a leader line attached to the curve.
        """
        lines = []
        for ref in refs:
            if isinstance(ref, tuple):
                drawing, subpath = ref
                lines.append(self.page.polylines(drawing)[subpath])
            else:
                lines.extend(self.page.polylines(ref))

        if clip_x is None:
            return lines

        lo, hi = sorted(self.x.to_plot(np.array(clip_x)))
        return [
            kept
            for line in lines
            for kept in runs(line, (line[:, 0] >= lo) & (line[:, 0] <= hi))
        ]

    def outlined_curve(self, index: int, trim: float = 0.8) -> Curve:
        """Both edges of a curve that the PDF stores as a filled outline.

        Some sheets carry every stroke converted to its outline: a
        curve is then a closed polygon around the line, not the line.
        `resample` averages the two crossings at each grid line,
        which is the centre of the stroke: pass it a `spread` above
        the stroke's vertical thickness.

        `trim` (plot units, about one stroke width) cuts the end caps
        off, where a grid line would cross a cap instead of both
        edges.
        """
        lines = self.page.polylines(index)
        lo = min(line[:, 0].min() for line in lines) + trim
        hi = max(line[:, 0].max() for line in lines) - trim

        clip_x = tuple(self.x.to_value(np.array([lo, hi])))
        return self.curve(index, clip_x=clip_x)

    def dotted_curve(self, index: int) -> Curve:
        """Centre line of a dotted curve stored as one outline per dot.

        The dots' centroids, joined in order of x: the curve must be
        single-valued in x.
        """
        dots = self.page.polylines(index)
        centres = [dot[:-1].mean(axis=0) for dot in dots if len(dot) > 2]
        return [np.array(sorted(centres, key=lambda c: c[0]))]

    def overlay(self, path: Path, table: Table, margin: float = 28.0,
                zoom: float = 4.0) -> Path:
        """Draw the table's points over the page, save a PNG, report.

        Open the PNG: every dot must sit on its curve, and the first
        and last dots must reach the curve's ends. A dot is a disc in
        its column's `PALETTE` colour with a black rim.
        """
        # A fresh copy: dots of an earlier overlay stay off this one
        doc, page = _upright(self.page.pdf, self.page.number)

        shape = page.new_shape()
        xs = self.x.to_plot(table.x)
        ys_all = []
        for name, values in table.columns.items():
            ys = self.y.to_plot(values)
            ys_all.extend(ys[~np.isnan(ys)])

            for px, py in zip(xs[::EVERY], ys[::EVERY]):
                if not np.isnan(py):
                    shape.draw_circle((px, py), DOT_RADIUS)
            shape.finish(color=RIM, fill=PALETTE.get(name, OTHER),
                         width=DOT_RIM)
        shape.commit()

        clip = (xs.min() - margin, min(ys_all) - margin,
                xs.max() + margin, max(ys_all) + margin)
        pixmap = page.get_pixmap(matrix=pymupdf.Matrix(zoom, zoom),
                                 clip=pymupdf.Rect(clip))
        path.parent.mkdir(parents=True, exist_ok=True)
        pixmap.save(path)
        doc.close()

        self.report(path.stem, table)
        return path
