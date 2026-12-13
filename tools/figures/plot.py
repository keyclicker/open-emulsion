"""Draw the figures of `docs/papers` from the experiments' CSV tables.

    cargo run -p emulsion-core --example experiments
    cd tools/figures && uv run python plot.py

Reads `.scratch/experiments/*.csv` (`OE_SCRATCH` moves `.scratch`; a
directory given as argument wins) and writes
`docs/papers/figures/*.png`. One function per figure.

All figures share one style: white background, one font size, thin
lines; red, green, blue for the r, g, b records and cyan, magenta,
yellow for the dyes. No titles: captions live in the papers.
"""

import csv
import io
import os
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt
import numpy as np
from matplotlib.colors import ListedColormap
from matplotlib.lines import Line2D
from matplotlib.patches import Patch, Polygon
from matplotlib.path import Path as Path2D
from PIL import Image

REPO = Path(__file__).resolve().parents[2]
SCRATCH = Path(os.environ.get("OE_SCRATCH", REPO / ".scratch")).expanduser()
OUT = REPO / "docs" / "papers" / "figures"

# ---------------------------------------------------------------------
# Style
# ---------------------------------------------------------------------

DPI = 200
WIDTH = 8.0  # inches: 1600 px, the widest a figure may be
FONT = 9
LINE = 1.1
LIMIT_KB = 150

INK = "#0b0b0b"
MUTED = "#52514e"
GRID = "#e6e5e1"

# Records and the dyes they form. Lightness differs within each set,
# so the three stay apart under red-green colour blindness.
RECORD = {"r": "#c22a1f", "g": "#35b24a", "b": "#2a62d6"}
DYE = {"cyan": "#1aa7c9", "magenta": "#b8287f", "yellow": "#c49000"}
MARKER = {"r": "o", "g": "s", "b": "^"}

# Anything else that needs telling apart, in this fixed order
SERIES = [
    "#2a78d6",
    "#eb6834",
    "#1baf7a",
    "#eda100",
    "#e87ba4",
    "#008300",
    "#6250d6",
    "#e34948",
]

NAMES = {
    "kodak_vision3_500t_5219": "Vision3 500T 5219",
    "kodak_vision3_250d_5207": "Vision3 250D 5207",
    "kodak_vision3_200t_5213": "Vision3 200T 5213",
    "kodak_vision3_50d_5203": "Vision3 50D 5203",
    "kodak_portra_400": "Portra 400",
    "kodak_portra_160": "Portra 160",
    "fuji_pro_400h": "Fuji Pro 400H",
    "kodak_vision_2383": "Vision 2383",
    "kodak_endura_premier": "Endura Premier",
    "status_m": "Status M",
    "apd": "APD",
    "arriscan": "ARRISCAN LEDs",
    "scanity": "Scanity LEDs",
    "camera nikon_d850 led_b3": "Nikon D850, white LED",
    "print kodak_vision_2383": "2383 under printer light",
    "print kodak_endura_premier": "Endura under enlarger",
}

plt.rcParams.update(
    {
        "font.family": "DejaVu Sans",
        "font.size": FONT,
        "axes.titlesize": FONT,
        "axes.labelsize": FONT,
        "xtick.labelsize": FONT,
        "ytick.labelsize": FONT,
        "legend.fontsize": FONT,
        "text.color": INK,
        "axes.labelcolor": INK,
        "axes.edgecolor": MUTED,
        "xtick.color": MUTED,
        "ytick.color": MUTED,
        "axes.linewidth": 0.6,
        "xtick.major.width": 0.6,
        "ytick.major.width": 0.6,
        "xtick.minor.width": 0.4,
        "ytick.minor.width": 0.4,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "axes.grid": True,
        "axes.axisbelow": True,
        "grid.color": GRID,
        "grid.linewidth": 0.5,
        "lines.linewidth": LINE,
        "lines.markersize": 3.5,
        "legend.frameon": False,
        "legend.handlelength": 1.8,
        "figure.facecolor": "white",
        "axes.facecolor": "white",
        "figure.constrained_layout.use": True,
    }
)


def name(key):
    """A readable label for a stock, scanner or preset id."""
    return NAMES.get(key, key.replace("_", " "))


def figure(height, rows=1, cols=1, width=WIDTH, **options):
    """A figure `width` × `height` inches with a grid of axes."""
    return plt.subplots(rows, cols, figsize=(width, height), **options)


def tag(ax, letter):
    """Mark a panel with a letter for the caption to refer to."""
    ax.text(
        0.0, 1.03, letter, transform=ax.transAxes, weight="bold", va="bottom"
    )


def save(fig, stem):
    """Write `fig` as a palette PNG and report its size."""
    buffer = io.BytesIO()
    fig.savefig(buffer, format="png", dpi=DPI, facecolor="white")
    plt.close(fig)

    # 256 colours are plenty for flat graphics and a third of the bytes
    image = Image.open(buffer).convert("RGB")
    image = image.quantize(
        colors=256,
        method=Image.Quantize.MEDIANCUT,
        dither=Image.Dither.NONE,
    )

    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"{stem}.png"
    image.save(path, optimize=True)

    size = path.stat().st_size / 1000
    note = "" if size <= LIMIT_KB and image.width <= 1600 else "  TOO BIG"
    print(f"{path.name:32} {image.width}×{image.height}  {size:4.0f} kB{note}")


# ---------------------------------------------------------------------
# Tables
# ---------------------------------------------------------------------


class Table:
    """A CSV table of the experiments, filtered by column values."""

    def __init__(self, header, rows):
        self.header = header
        self.rows = rows

    @classmethod
    def load(cls, directory, stem):
        """Read `<directory>/<stem>.csv`."""
        with open(directory / f"{stem}.csv", newline="") as file:
            header, *rows = csv.reader(file)
        return cls(header, rows)

    def where(self, **equals):
        """The rows whose columns hold these values."""
        keep = self.rows
        for column, value in equals.items():
            index = self.header.index(column)
            keep = [row for row in keep if row[index] == str(value)]
        return Table(self.header, keep)

    def text(self, column):
        """A column as strings."""
        index = self.header.index(column)
        return [row[index] for row in self.rows]

    def __getitem__(self, column):
        """A column as numbers; empty cells are NaN."""
        return np.array([float(v) if v else np.nan for v in self.text(column)])

    def unique(self, column):
        """Distinct values of a column, in order of appearance."""
        return list(dict.fromkeys(self.text(column)))

    def __len__(self):
        return len(self.rows)


class Tables:
    """The experiments' output directory, tables loaded on demand."""

    def __init__(self, directory):
        self.directory = directory
        self.cache = {}

    def __getitem__(self, stem):
        if stem not in self.cache:
            self.cache[stem] = Table.load(self.directory, stem)
        return self.cache[stem]


def srgb(linear):
    """Linear sRGB → display code values, clipped to the gamut."""
    v = np.clip(np.asarray(linear, dtype=float), 0.0, 1.0)
    return np.where(v <= 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055)


# ---------------------------------------------------------------------
# A. Stock data overview
# ---------------------------------------------------------------------


def mtf_panel(ax, tables, stock, parts_of=None):
    """Published MTF points and the fitted model of one stock.

    The model is drawn as the datasheet would plot it: its MTF, or
    its response to a square wave where the sheet plots that.
    `parts_of` names a record whose optical and chemical factors are
    drawn apart. Returns False if the stock has no MTF.
    """
    published = tables["d_mtf_published"].where(stock=stock)
    model = tables["d_mtf_model"].where(stock=stock)
    if not len(published):
        return False

    for record in published.unique("record"):
        colour = RECORD.get(record, INK)
        points = published.where(record=record)
        curve = model.where(record=record)

        ax.plot(
            points["cycles_per_mm"][::3],
            points["percent"][::3] / 100,
            MARKER.get(record, "o"),
            color=colour,
            markerfacecolor="white",
            markeredgewidth=0.7,
        )
        ax.plot(curve["cycles_per_mm"], curve["response"], color=colour)

        if record == parts_of:
            f = curve["cycles_per_mm"]
            ax.plot(f, curve["optical"], "--", color=colour, linewidth=0.8)
            ax.plot(f, curve["chemical"], ":", color=colour, linewidth=0.9)

    frequency_axis(ax)
    ax.set_ylim(0, 1.25)
    return True


def frequency_axis(ax, lo=1, hi=200):
    """A log axis of spatial frequency with plain tick labels."""
    ticks = [f for f in (1, 2, 5, 10, 20, 50, 100, 200) if lo <= f <= hi]

    ax.set_xscale("log")
    ax.set_xlim(lo, hi)
    ax.set_xticks(ticks, [str(f) for f in ticks])
    ax.minorticks_off()


def stock_overview(tables, stock):
    """One stock as the engine loads it: sensitivities, dyes, curves, MTF."""
    fig, axes = figure(6.0, 2, 2)
    (ax_s, ax_d), (ax_c, ax_m) = axes

    # ------------------------------------------------------------------
    # Spectral sensitivity, linear, common peak at 1
    # ------------------------------------------------------------------

    sensitivity = tables["a_sensitivity"].where(stock=stock)
    nm = sensitivity["wavelength_nm"]
    peak = max(sensitivity[k].max() for k in RECORD)
    for record, colour in RECORD.items():
        ax_s.plot(nm, sensitivity[record] / peak, color=colour, label=record)

    ax_s.set_xlabel("wavelength, nm")
    ax_s.set_ylabel("relative sensitivity (linear)")
    ax_s.set_xlim(360, 780)
    ax_s.set_ylim(0, 1.05)
    ax_s.legend(title="record")
    tag(ax_s, "a")

    # ------------------------------------------------------------------
    # Dyes per unit amount, and what the film looks like without them
    # ------------------------------------------------------------------

    dyes = tables["a_dyes"].where(stock=stock)
    top = 0.0
    for dye, colour in DYE.items():
        ax_d.plot(nm, dyes[dye], color=colour, label=dye)
        top = max(top, dyes[dye].max())
    ax_d.plot(nm, dyes["dmin"], color=MUTED, linestyle="--", label="D-min")
    if np.isfinite(dyes["midscale"]).any():
        ax_d.plot(
            nm,
            dyes["midscale"],
            color=INK,
            linestyle=":",
            label="published neutral",
        )
        top = max(top, np.nanmax(dyes["midscale"]))

    # Headroom for the legend: the curves fill the frame
    ax_d.axhline(0, color=MUTED, linewidth=0.5)
    ax_d.set_xlabel("wavelength, nm")
    ax_d.set_ylabel("spectral density")
    ax_d.set_xlim(360, 780)
    ax_d.set_ylim(-0.1, 1.42 * top)
    ax_d.legend(ncols=3, loc="upper center", columnspacing=1.2)
    tag(ax_d, "b")

    # ------------------------------------------------------------------
    # Published curves and the unmixed dye amounts
    # ------------------------------------------------------------------

    curves = tables["a_curves"].where(stock=stock)
    published = curves.where(series="published")
    lo, hi = published["log_exposure"].min(), published["log_exposure"].max()

    for (record, colour), dye in zip(RECORD.items(), DYE):
        drawn = published.where(record=record)
        ax_c.plot(drawn["log_exposure"], drawn["value"], color=colour)

        amount = curves.where(series="amount", record=record)
        ax_c.plot(
            amount["log_exposure"],
            amount["value"],
            color=DYE[dye],
            linestyle="--",
        )

    gray = tables["a_stocks"].where(stock=stock)["gray_log_exposure"][0]
    if np.isfinite(gray):
        ax_c.axvline(gray, color=MUTED, linewidth=0.6, linestyle=":")
        ax_c.annotate(
            "18 % gray",
            (gray, 1.0),
            xycoords=("data", "axes fraction"),
            xytext=(3, -2),
            textcoords="offset points",
            va="top",
            color=MUTED,
        )

    ax_c.set_xlim(lo - 0.8, hi + 0.8)
    ax_c.set_ylim(bottom=0)
    ax_c.set_xlabel("log₁₀ exposure (datasheet axis)")
    ax_c.set_ylabel("density · dye amount")
    ax_c.legend(
        handles=[
            Line2D([], [], color=INK, label="published density"),
            Line2D([], [], color=INK, linestyle="--", label="dye amount"),
        ],
        loc="upper left",
    )
    tag(ax_c, "c")

    # ------------------------------------------------------------------
    # MTF
    # ------------------------------------------------------------------

    if mtf_panel(ax_m, tables, stock):
        ax_m.legend(
            handles=[
                Line2D(
                    [],
                    [],
                    color=INK,
                    marker="o",
                    linestyle="",
                    markerfacecolor="white",
                    label="published",
                ),
                Line2D([], [], color=INK, label="fitted model"),
            ],
            loc="lower left",
        )
    else:
        ax_m.text(
            0.5,
            0.5,
            "no MTF in the datasheet",
            transform=ax_m.transAxes,
            ha="center",
            color=MUTED,
        )
        frequency_axis(ax_m)
        ax_m.set_ylim(0, 1.25)

    ax_m.set_xlabel("spatial frequency, cycles/mm")
    ax_m.set_ylabel("response")
    tag(ax_m, "d")

    save(fig, f"stock_{stock}")


# ---------------------------------------------------------------------
# B. Unmixing
# ---------------------------------------------------------------------


def unmixing(tables, stock="kodak_vision3_500t_5219"):
    """Published dyes, their fitted sum over D-min, the midscale neutral."""
    spectra = tables["b_spectra"].where(stock=stock)
    nm = spectra["wavelength_nm"]

    fig, (ax, ax_r) = figure(
        4.6, 2, 1, sharex=True, gridspec_kw={"height_ratios": [3.2, 1]}
    )

    for dye, colour in DYE.items():
        ax.plot(nm, spectra[dye], color=colour, label=f"{dye} × fitted amount")
    ax.plot(nm, spectra["dmin"], color=MUTED, linestyle="--", label="D-min")
    ax.plot(nm, spectra["fitted"], color=INK, label="D-min + fitted dyes")
    ax.plot(
        nm[::2],
        spectra["midscale"][::2],
        "o",
        color=INK,
        markerfacecolor="white",
        markeredgewidth=0.7,
        label="midscale neutral (published)",
    )

    ax.axhline(0, color=MUTED, linewidth=0.5)
    ax.set_ylabel("spectral density")
    ax.legend(ncols=2, loc="upper right")
    tag(ax, "a")

    ax_r.plot(nm, spectra["residual"], color=INK)
    ax_r.axhline(0, color=MUTED, linewidth=0.5)
    ax_r.set_ylim(-0.03, 0.03)
    ax_r.set_xlim(360, 780)
    ax_r.set_xlabel("wavelength, nm")
    ax_r.set_ylabel("residual")
    tag(ax_r, "b")

    save(fig, f"unmixing_{stock.rsplit('_', 1)[-1]}")


# ---------------------------------------------------------------------
# C. Spectral upsampling
# ---------------------------------------------------------------------

CHART = "target_colorchecker_classic"


def upsampling_error(tables):
    """Exposure error of every ColorChecker patch, per film and record."""
    patches = tables["c_patches"].where(path="srgb", target=CHART)
    films = patches.unique("film")

    fig, axes = figure(1.45 * len(films) + 1.0, len(films), 1, sharex=True)

    # One frame for all films, a tenth of a decade beyond the data
    errors = np.concatenate([patches[f"error_{r}"] for r in RECORD])
    lo = np.floor(np.nanmin(errors) * 10 - 0.5) / 10
    hi = np.ceil(np.nanmax(errors) * 10 + 0.5) / 10

    for ax, film, letter in zip(axes, films, "abcdefgh"):
        rows = patches.where(film=film)
        x = np.arange(len(rows))

        ax.axhline(0, color=MUTED, linewidth=0.6)
        for record, colour in RECORD.items():
            ax.plot(
                x,
                rows[f"error_{record}"],
                MARKER[record],
                color=colour,
                markersize=4,
                label=record,
            )

        ax.set_ylim(lo, hi)
        ax.set_yticks(np.arange(np.ceil(lo * 10), np.floor(hi * 10) + 1) / 10)
        ax.set_ylabel("log₁₀ error")
        ax.text(
            0.995,
            0.06,
            name(film),
            transform=ax.transAxes,
            ha="right",
            color=MUTED,
        )
        tag(ax, letter)

    labels = [p.replace("_", " ") for p in patches.where(film=films[0]).text("patch")]
    axes[-1].set_xticks(np.arange(len(labels)), labels, rotation=55, ha="right")
    axes[-1].set_xlim(-0.6, len(labels) - 0.4)
    axes[0].legend(title="record", ncols=3, loc="upper right")

    save(fig, "upsampling_error")


def upsampling_spectra(tables, patches=("cyan", "light_skin", "red")):
    """Measured reflectance of three patches and their upsampled stand-ins."""
    spectra = tables["c_spectra"].where(target=CHART)

    fig, axes = figure(2.9, 1, len(patches), sharey=True)

    for ax, patch, letter in zip(axes, patches, "abc"):
        rows = spectra.where(patch=patch)
        nm, stand_in = rows["wavelength_nm"], rows["upsampled"]

        ax.plot(nm, rows["measured"], color=INK, label="measured")
        ax.plot(nm, stand_in, color=SERIES[1], label="upsampled")

        ax.text(
            0.04,
            0.93,
            patch.replace("_", " "),
            transform=ax.transAxes,
            va="top",
            color=MUTED,
        )
        ax.set_xlim(380, 780)
        ax.set_ylim(0, 1.0)
        ax.set_xlabel("wavelength, nm")
        tag(ax, letter)

    axes[0].set_ylabel("reflectance")
    axes[0].legend(loc="upper right")

    save(fig, "upsampling_spectra")


def upsampling_brightness(tables):
    """Exposure error against the brightness of the upsampled spectra."""
    sweep = tables["c_brightness"].where(target=CHART)
    films = sweep.unique("film")

    fig, axes = figure(3.0, 1, 3, sharey=True)

    for ax, record, letter in zip(axes, RECORD, "abc"):
        for film, colour in zip(films, SERIES):
            rows = sweep.where(film=film, record=record)
            ax.plot(
                rows["brightness"],
                rows["rms"],
                "-o",
                color=colour,
                label=name(film),
            )

        ax.text(
            0.04,
            0.93,
            f"{record} record",
            transform=ax.transAxes,
            va="top",
            color=MUTED,
        )
        ax.set_xlim(0.05, 0.95)
        ax.set_ylim(0, 0.16)
        ax.set_xlabel("brightness")
        tag(ax, letter)

    axes[0].set_ylabel("rms of log₁₀ exposure error")
    axes[1].legend(loc="upper right")

    save(fig, "upsampling_brightness")


def upsampling_grid(tables):
    """Where on the chromaticity diagram the grid has spectra of its own."""
    grid = tables["c_grid"]
    xs, ys = np.unique(grid["x"]), np.unique(grid["y"])
    solved = grid["miss"].reshape(len(ys), len(xs)) < 1e-6

    locus = tables["c_locus"]
    outline = np.column_stack([locus["x"], locus["y"]])
    points = np.column_stack([grid["x"], grid["y"]])
    within = Path2D(outline).contains_points(points).reshape(solved.shape)

    # 0: outside the locus, 1: solved, 2: inside but filled from towards white
    classes = np.where(within, np.where(solved, 1, 2), 0)

    fig, ax = figure(5.2, width=5.6)
    ax.grid(False)
    ax.pcolormesh(
        xs,
        ys,
        classes,
        cmap=ListedColormap(["white", "#d7e5f7", SERIES[1]]),
        vmin=0,
        vmax=2,
        shading="nearest",
        rasterized=True,
    )
    ax.plot(*np.vstack([outline, outline[:1]]).T, color=INK, linewidth=0.8)

    gamuts = [
        ("sRGB", [[0.64, 0.33], [0.30, 0.60], [0.15, 0.06]], "-"),
        ("Rec. 2020", [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046]], "--"),
    ]
    for label, primaries, style in gamuts:
        triangle = np.array(primaries + primaries[:1])
        ax.plot(*triangle.T, color=INK, linewidth=0.7, linestyle=style)
        ax.annotate(
            label,
            triangle[1],
            xytext=(5, 2),
            textcoords="offset points",
        )

    cells = tables["c_cells"].where(target=CHART)
    ax.plot(
        cells["x"],
        cells["y"],
        "o",
        color="white",
        markeredgecolor=INK,
        markeredgewidth=0.7,
        markersize=4,
    )

    ax.set_aspect("equal")
    ax.set_xlim(0, 0.75)
    ax.set_ylim(0, 0.85)
    ax.set_xlabel("x")
    ax.set_ylabel("y")
    ax.legend(
        handles=[
            Patch(color="#d7e5f7", label="solved"),
            Patch(color=SERIES[1], label="filled from towards white"),
            Line2D(
                [],
                [],
                color=INK,
                marker="o",
                linestyle="",
                markerfacecolor="white",
                label="ColorChecker patch",
            ),
        ],
        loc="upper right",
    )

    save(fig, "upsampling_grid")


# ---------------------------------------------------------------------
# D. MTF fits
# ---------------------------------------------------------------------

MTF_STOCKS = [
    "kodak_vision3_500t_5219",
    "kodak_vision3_250d_5207",
    "kodak_vision3_50d_5203",
    "kodak_portra_400",
    "kodak_portra_160",
    "fuji_pro_400h",
]


def mtf_fits(tables, split=("kodak_portra_160", "g")):
    """Published MTF and the fitted model for six stocks.

    For `split` (a stock and a record) the model's optical and
    chemical factors are drawn apart.
    """
    fig, axes = figure(5.2, 2, 3, sharex=True, sharey=True)

    for ax, stock, letter in zip(axes.flat, MTF_STOCKS, "abcdef"):
        parts_of = split[1] if stock == split[0] else None
        mtf_panel(ax, tables, stock, parts_of)

        ax.text(0.04, 0.06, name(stock), transform=ax.transAxes, color=MUTED)
        tag(ax, letter)

    # The adjacency factor alone climbs to 1 / (1 − m)
    axes[0, 0].set_ylim(0, 1.65)
    for ax in axes[-1]:
        ax.set_xlabel("spatial frequency, cycles/mm")
    for ax in axes[:, 0]:
        ax.set_ylabel("response")

    axes[0, 0].legend(
        handles=[
            Line2D([], [], color=colour, marker=MARKER[r], label=r)
            for r, colour in RECORD.items()
        ],
        title="record",
        loc="center left",
        bbox_to_anchor=(0.02, 0.42),
    )
    list(axes.flat)[MTF_STOCKS.index(split[0])].legend(
        handles=[
            Line2D([], [], color=INK, label="model"),
            Line2D([], [], color=INK, linestyle="--", label="scatter"),
            Line2D([], [], color=INK, linestyle=":", label="adjacency"),
        ],
        loc="center left",
        bbox_to_anchor=(0.02, 0.42),
    )

    save(fig, "mtf_fits")


# ---------------------------------------------------------------------
# F. Tone and colour of the looks
# ---------------------------------------------------------------------

TONE_PRESETS = [
    "vision3_500t_2383",
    "vision3_500t_2393",
    "eterna_500t_3513",
    "eterna_vivid_500t_3513",
    "portra_400_endura",
    "ektar_100_endura",
    "portra_400_scan",
    "vision3_500t_scan",
]

RENDITION_PRESETS = [
    "vision3_250d_2383",
    "portra_400_endura",
    "eterna_250d_3513",
    "vision3_500t_scan",
]


def tone_curves(tables):
    """Tone curves of eight looks: output luminance against scene exposure."""
    tone = tables["f_tone"]
    presets = [p for p in TONE_PRESETS if p in tone.unique("preset")]

    fig, ax = figure(4.8)

    stops = np.array([-8.0, 8.0])
    ax.plot(stops, 0.18 * 2**stops, color=MUTED, linewidth=0.6, linestyle=":")
    ax.annotate(
        "output = scene",
        (3.3, 0.18 * 2**3.3),
        xytext=(8, -2),
        textcoords="offset points",
        va="top",
        color=MUTED,
    )

    for preset, colour in zip(presets, SERIES):
        rows = tone.where(preset=preset)
        style = "--" if preset.endswith("_scan") else "-"
        ax.plot(
            rows["stops"],
            rows["luminance"],
            color=colour,
            linestyle=style,
            label=name(preset),
        )

    ax.set_yscale("log")
    ax.set_xlim(-8, 8)
    ax.set_ylim(1.5e-3, 2.0)
    ax.set_xticks(np.arange(-8, 9, 2))
    ax.set_xlabel("scene exposure, stops from an 18 % gray")
    ax.set_ylabel("output luminance (display white = 1)")
    ax.legend(loc="lower right", ncols=2)

    save(fig, "tone_curves")


def patch_grid(ax, rows):
    """A ColorChecker whose patches are split: scene above, render below."""
    scene = srgb(np.column_stack([rows[f"scene_{c}"] for c in "rgb"]))
    out = srgb(np.column_stack([rows[f"out_{c}"] for c in "rgb"]))

    for index in range(len(rows)):
        x, y = index % 6, 3 - index // 6
        corners = np.array([[x, y], [x + 0.92, y], [x + 0.92, y + 0.92], [x, y + 0.92]])

        # Upper-left triangle: the scene; lower-right: the render
        ax.add_patch(Polygon(corners[[0, 2, 3]], color=scene[index], linewidth=0))
        ax.add_patch(Polygon(corners[[0, 1, 2]], color=out[index], linewidth=0))

    ax.set_xlim(-0.04, 5.96)
    ax.set_ylim(-0.04, 3.96)
    ax.set_aspect("equal")
    ax.axis("off")


def colorchecker_looks(tables):
    """The ColorChecker through four looks, scene against render."""
    patches = tables["f_colorchecker"]
    presets = [p for p in RENDITION_PRESETS if p in patches.unique("preset")]

    fig, axes = figure(5.9, 2, 2)
    for ax, preset, letter in zip(axes.flat, presets, "abcd"):
        patch_grid(ax, patches.where(preset=preset))
        ax.text(
            0.0,
            -0.03,
            f"{letter}   {name(preset)}",
            transform=ax.transAxes,
            va="top",
        )

    fig.supxlabel(
        "upper left of each patch: scene · lower right: rendered",
        fontsize=FONT,
        color=MUTED,
    )

    save(fig, "colorchecker_looks")


# ---------------------------------------------------------------------
# G. Scanner crosstalk
# ---------------------------------------------------------------------


def scanner_weights(tables, negative="kodak_vision3_250d_5207"):
    """What each scanner channel sees, over the dyes of one negative."""
    weights = tables["g_weights"]
    scanners = weights.unique("scanner")
    dyes = tables["a_dyes"].where(stock=negative)

    fig, axes = figure(6.4, 4, 2, sharex=True, sharey=True)
    panels = list(axes.flat)

    for ax, scanner, letter in zip(panels, scanners, "abcdefgh"):
        rows = weights.where(scanner=scanner)
        nm = rows["wavelength_nm"]

        for record, colour in RECORD.items():
            channel = rows[record] / rows[record].max()
            ax.fill_between(nm, channel, color=colour, alpha=0.22, linewidth=0)
            ax.plot(nm, channel, color=colour, linewidth=0.9)

        for dye, colour in DYE.items():
            ax.plot(
                dyes["wavelength_nm"],
                dyes[dye] / dyes[dye].max(),
                color=colour,
                linestyle="--",
            )

        ax.text(0.99, 0.84, name(scanner), transform=ax.transAxes, ha="right")
        ax.set_xlim(380, 740)
        ax.set_ylim(-0.08, 1.25)
        ax.set_yticks([0, 0.5, 1])
        tag(ax, letter)

    # The spare panel holds the legend
    for ax in panels[len(scanners) :]:
        ax.axis("off")
        ax.legend(
            handles=[
                Line2D([], [], color=c, label=f"{r} channel")
                for r, c in RECORD.items()
            ]
            + [
                Line2D([], [], color=c, linestyle="--", label=f"{d} dye")
                for d, c in DYE.items()
            ],
            ncols=2,
            loc="center",
        )

    for ax in (axes[-1, 0], panels[len(scanners) - 2]):
        ax.set_xlabel("wavelength, nm")
        ax.tick_params(labelbottom=True)
    fig.supylabel("relative weight · density per unit dye", fontsize=FONT)

    save(fig, "scanner_weights")


def scanner_purity(tables):
    """How cleanly each scanner separates the three dyes."""
    purity = tables["g_purity"]
    labels = [name(s) for s in purity.text("scanner")]
    y = np.arange(len(labels))[::-1]

    fig, (ax_d, ax_o) = figure(3.0, 1, 2, sharey=True)

    panels = [
        (ax_d, "determinant", "determinant of the crosstalk matrix", "a"),
        (ax_o, "mean_off_diagonal", "mean off-diagonal entry", "b"),
    ]
    for ax, column, label, letter in panels:
        values = purity[column]
        ax.barh(y, values, height=0.62, color=SERIES[0])

        for position, value in zip(y, values):
            ax.annotate(
                f"{value:.3f}",
                (value, position),
                xytext=(3, 0),
                textcoords="offset points",
                va="center",
            )

        ax.set_xlim(0, values.max() * 1.18)
        ax.set_xlabel(label)
        ax.grid(axis="y", visible=False)
        tag(ax, letter)

    ax_d.set_yticks(y, labels)

    save(fig, "scanner_purity")


# ---------------------------------------------------------------------
# H. Image structure
# ---------------------------------------------------------------------


def halation_profile(tables):
    """Radial profile of the halo for three bases."""
    profile = tables["h_halation_profile"]
    table = tables["h_halation"]

    fig, ax = figure(4.0)

    styles = {"acetate": SERIES[0], "polyester": SERIES[1]}
    for case in profile.unique("case"):
        rows = profile.where(case=case)
        base = case.split()[0]
        dyed = "dye layer" in case

        ax.plot(
            rows["r_um"],
            rows["profile"],
            color=styles[base],
            linestyle="--" if dyed else "-",
            label=case.replace(" no ", ", no ").replace(" dye ", ", dye "),
        )

        # The ring: where reflection off the base becomes total
        if not dyed:
            ring = table.where(case=case)["ring_um"][0]
            left = base == "polyester"
            ax.axvline(ring, color=styles[base], linewidth=0.5, linestyle=":")
            ax.annotate(
                f"{ring:.0f} µm",
                (ring, 1.0),
                xycoords=("data", "axes fraction"),
                xytext=(-3 if left else 3, -2),
                textcoords="offset points",
                va="top",
                ha="right" if left else "left",
                color=styles[base],
            )

    ax.set_yscale("log")
    ax.set_xlim(0, 900)
    ax.set_ylim(1e-6, 2.0)
    ax.set_xlabel("distance from the point of light, µm")
    ax.set_ylabel("returned irradiance per unit area")
    ax.legend(loc="lower left")

    save(fig, "halation_profile")


def grain_sigma(tables):
    """Granularity against dye amount, per record, for five stocks."""
    sigma = tables["h_grain_sigma"]
    stocks = sigma.unique("stock")

    fig, axes = figure(5.0, 2, 3, sharex=True)
    panels = list(axes.flat)

    for ax, stock, letter in zip(panels, stocks, "abcde"):
        rows = sigma.where(stock=stock)
        for record, colour in RECORD.items():
            ax.plot(rows["amount"], rows[record], color=colour, label=record)

        source = rows.text("source")[0]
        ax.text(
            0.97,
            0.95,
            f"{name(stock)}\n{'measured' if source == 'published' else 'scaled donor'}",
            transform=ax.transAxes,
            va="top",
            ha="right",
            color=MUTED,
        )
        ax.set_ylim(0, 34)
        tag(ax, letter)

    # Last panel: the visual granularity of all of them
    ax = panels[len(stocks)]
    for stock, colour in zip(stocks, SERIES):
        rows = sigma.where(stock=stock)
        ax.plot(rows["amount"], rows["visual"], color=colour, label=name(stock))
    ax.set_ylim(0, 34)
    ax.legend(title="visual", loc="upper right", labelspacing=0.2)
    tag(ax, "f")

    panels[2].legend(title="record", loc="center right")
    for ax in axes[-1]:
        ax.set_xlabel("dye amount")
        ax.set_xlim(0, 2.5)
    for ax in axes[:, 0]:
        ax.set_ylabel("σ_D × 1000, 48 µm aperture")

    save(fig, "grain_sigma")


def grain_fields(tables, pixel_um=6.0, zoom=4):
    """Rendered flat gray fields of the finest and the coarsest stock."""
    field = tables["h_grain_field"]
    stocks = field.unique("stock")

    def image(stock):
        rows = field.where(stock=stock)
        side = int(rows["x"].max()) + 1
        rgb = np.column_stack([rows[c] for c in "rgb"])
        return np.clip(rgb.reshape(side, side, 3), 0, 1)

    images = [image(stock) for stock in stocks]
    side = images[0].shape[0]

    # Every film pixel is `zoom` figure pixels: nothing is resampled
    width_px, gap_px, margin_px = int(WIDTH * DPI), 32, 16
    shown = min(side, (width_px - 2 * margin_px - gap_px) // (2 * zoom))
    label_px = 70
    height_px = shown * zoom + label_px + margin_px

    fig = plt.figure(figsize=(WIDTH, height_px / DPI), layout="none")
    for index, (stock, pixels) in enumerate(zip(stocks, images)):
        left = margin_px + index * (shown * zoom + gap_px)
        ax = fig.add_axes(
            [
                left / width_px,
                label_px / height_px,
                shown * zoom / width_px,
                shown * zoom / height_px,
            ]
        )
        ax.imshow(pixels[:shown, :shown], interpolation="nearest")
        ax.axis("off")

        # A bar 200 µm long under the corner of the field
        bar_px = 200 / pixel_um
        ax.plot(
            [0, bar_px],
            [shown + 5, shown + 5],
            color=INK,
            linewidth=1.5,
            clip_on=False,
        )
        ax.set_xlim(-0.5, shown - 0.5)
        ax.set_ylim(shown - 0.5, -0.5)
        ax.text(
            bar_px + 4,
            shown + 5,
            f"200 µm      {'ab'[index]}   {name(stock)}",
            va="center",
        )

    save(fig, "grain_fields")


def grain_selwyn(tables, record="g"):
    """Noise of the rendered negative against the area it is averaged over."""
    selwyn = tables["h_grain_selwyn"].where(record=record)
    aperture = tables["h_grain_aperture"]
    stocks = selwyn.unique("stock")

    fig, ax = figure(4.2, width=6.4)

    for stock, colour in zip(stocks, SERIES):
        rows = selwyn.where(stock=stock)

        # The published figure: what Selwyn's law gives on 48 µm
        at_48 = rows.where(pixel_um="6.000000", box_um="48.000000")
        published = at_48["selwyn"][0] * 48 / np.sqrt(np.pi * 24**2)

        side = aperture["side_um"]
        ax.plot(
            side,
            published * aperture["selwyn"],
            color=colour,
            linewidth=0.7,
            linestyle=(0, (4, 2)),
        )
        ax.plot(side, published * aperture["model"], color=colour)

        for pixel, fill in (("6.000000", colour), ("1.500000", "white")):
            points = rows.where(pixel_um=pixel)
            ax.plot(
                points["box_um"],
                points["rms"],
                "o",
                color=colour,
                markerfacecolor=fill,
                markeredgewidth=0.8,
                markersize=4.5,
            )

    ax.axvline(48, color=MUTED, linewidth=0.6, linestyle=":")
    ax.text(50, 0.15, "the 48 µm\naperture's area", color=MUTED, va="top")

    ax.set_xscale("log")
    ax.set_yscale("log")
    ax.set_xlim(1, 300)
    ax.set_ylim(0.0007, 0.2)
    ax.set_xticks([1, 3, 10, 30, 100, 300], ["1", "3", "10", "30", "100", "300"])
    ax.minorticks_off()
    ax.set_xlabel("side of the averaging box, µm")
    ax.set_ylabel(f"rms of the {DYE_OF[record]} dye amount")

    handles = [
        Line2D([], [], color=colour, label=name(stock))
        for stock, colour in zip(stocks, SERIES)
    ] + [
        Line2D(
            [],
            [],
            color=INK,
            linewidth=0.7,
            linestyle=(0, (4, 2)),
            label="Selwyn's law",
        ),
        Line2D([], [], color=INK, label="dye clouds"),
        Line2D([], [], color=INK, marker="o", linestyle="", label="6 µm pixels"),
        Line2D(
            [],
            [],
            color=INK,
            marker="o",
            linestyle="",
            markerfacecolor="white",
            label="1.5 µm pixels",
        ),
    ]
    ax.legend(handles=handles, loc="lower left")

    save(fig, "grain_selwyn")


def grain_spectrum(tables):
    """Noise power spectrum of the grain: model, render, and scanned."""
    spectrum = tables["h_grain_spectrum"]
    frequency = spectrum["cycles_per_mm"]

    fig, ax = figure(4.2, width=6.4)

    ax.plot(frequency, spectrum["model"], color=INK, label="dye clouds")
    for column, label, colour in (
        ("single", "6.5 µm clouds", SERIES[0]),
        ("cluster", "15 µm clusters", SERIES[1]),
    ):
        ax.plot(
            frequency,
            spectrum[column],
            color=colour,
            linewidth=0.8,
            label=label,
        )
    ax.plot(
        frequency,
        spectrum["measured"],
        "o",
        color=INK,
        markerfacecolor="white",
        markeredgewidth=0.8,
        markersize=4.5,
        label="slit scan of a render",
    )
    ax.plot(
        frequency,
        spectrum["scanned"],
        color=SERIES[2],
        linestyle=(0, (4, 2)),
        label="through the scanner's lens",
    )

    ax.set_yscale("log")
    ax.set_xlim(0, 160)
    ax.set_ylim(0.003, 1.5)
    ax.set_yticks([0.01, 0.03, 0.1, 0.3, 1], ["0.01", "0.03", "0.1", "0.3", "1"])
    ax.minorticks_off()
    ax.set_xlabel("spatial frequency on the film, cycles/mm")
    ax.set_ylabel("noise power, W(f) / W(0)")
    ax.legend(loc="lower left")

    save(fig, "grain_spectrum")


DYE_OF = {"r": "cyan", "g": "magenta", "b": "yellow"}


def edge_profile(tables):
    """Dye amount across a step edge, with and without adjacency."""
    edge = tables["h_edge"]
    stocks = edge.unique("stock")

    fig, axes = figure(3.6, 1, len(stocks), sharey=True)

    for ax, stock, letter in zip(axes, stocks, "ab"):
        for record, colour in RECORD.items():
            rows = edge.where(stock=stock, record=record)
            x = rows["x_um"]

            # Each record on its own step: 0 far left, 1 far right
            low, high = rows["amount"][0], rows["amount"][-1]
            scaled = lambda amount: (amount - low) / (high - low)

            ax.plot(x, scaled(rows["amount"]), color=colour, label=record)
            ax.plot(
                x,
                scaled(rows["amount_no_adjacency"]),
                color=colour,
                linestyle="--",
                linewidth=0.8,
            )

        ax.set_xlim(-200, 200)
        ax.set_ylim(-0.15, 1.15)
        ax.set_xlabel("distance from the edge, µm")
        ax.text(0.04, 0.9, name(stock), transform=ax.transAxes, color=MUTED)
        tag(ax, letter)

    axes[0].set_ylabel("dye amount, as a share of the step")
    axes[0].legend(title="record", loc="center left")
    axes[1].legend(
        handles=[
            Line2D([], [], color=INK, label="with adjacency"),
            Line2D([], [], color=INK, linestyle="--", label="scatter only"),
        ],
        loc="center right",
    )

    save(fig, "edge_profile")


def mtf_loop(tables, stock="kodak_vision3_250d_5207"):
    """Published MTF, the fitted model and the MTF measured on renders."""
    rendered = tables["h_mtf_rendered"].where(stock=stock)

    fig, ax = figure(4.4, width=6.4)

    for record, colour in RECORD.items():
        rows = rendered.where(record=record)
        f = rows["cycles_per_mm"]

        ax.plot(f, rows["model"], color=colour)
        ax.plot(
            f,
            rows["published"],
            MARKER[record],
            color=colour,
            markerfacecolor="white",
            markeredgewidth=0.7,
            markersize=6,
        )
        ax.plot(f, rows["rendered_10"], "x", color=colour, markersize=4)

    frequency_axis(ax, 1.8, 110)
    ax.set_ylim(0, 1.15)
    ax.set_xlabel("spatial frequency, cycles/mm")
    ax.set_ylabel("response")

    ax.legend(
        handles=[
            Line2D([], [], color=c, marker=MARKER[r], label=f"{r} record")
            for r, c in RECORD.items()
        ]
        + [
            Line2D(
                [],
                [],
                color=INK,
                marker="o",
                linestyle="",
                markerfacecolor="white",
                label="published",
            ),
            Line2D([], [], color=INK, label="fitted model"),
            Line2D(
                [],
                [],
                color=INK,
                marker="x",
                linestyle="",
                label="measured on renders",
            ),
        ],
        loc="lower left",
    )

    save(fig, "mtf_loop")


# ---------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------


def main():
    directory = Path(sys.argv[1]) if len(sys.argv) > 1 else SCRATCH / "experiments"
    tables = Tables(directory)

    for stock in tables["a_sensitivity"].unique("stock"):
        stock_overview(tables, stock)

    unmixing(tables)
    upsampling_error(tables)
    upsampling_spectra(tables)
    upsampling_brightness(tables)
    upsampling_grid(tables)
    mtf_fits(tables)
    tone_curves(tables)
    colorchecker_looks(tables)
    scanner_weights(tables)
    scanner_purity(tables)
    halation_profile(tables)
    grain_sigma(tables)
    grain_fields(tables)
    grain_selwyn(tables)
    grain_spectrum(tables)
    edge_profile(tables)
    mtf_loop(tables)


if __name__ == "__main__":
    main()
