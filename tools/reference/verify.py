"""Check `data/reference` against itself and against known numbers.

Two kinds of checks:

- bookkeeping: every CSV has an `index.toml` entry with the right
  columns, a uniform integer grid, and a sha256 that matches the cached
  source file;
- physics: values a correct table must reproduce (white points, peak
  positions, normalizations, one table rebuilt from another).

Exits non-zero if a check fails. The cross-checks against a second
carrier live in the generators, next to the download.
"""

import sys
import tomllib

import numpy as np

from common import OUT, SOURCES, sha256

FAILED: list[str] = []


def check(name: str, ok: bool, detail: str = "") -> None:
    """Print one check; remember a failure for the exit code."""
    print(f"{'ok  ' if ok else 'FAIL'} {name}{': ' + detail if detail else ''}")
    if not ok:
        FAILED.append(name)


def load(name: str) -> tuple[np.ndarray, dict[str, np.ndarray]]:
    """A reference CSV as (wavelengths, columns); empty cell = NaN."""
    header, *lines = (OUT / name).read_text().splitlines()
    cells = np.array(
        [[float(c) if c else np.nan for c in line.split(",")] for line in lines]
    )
    return cells[:, 0], dict(zip(header.split(",")[1:], cells[:, 1:].T))


def on_grid(target: np.ndarray, grid: np.ndarray, values: np.ndarray):
    """`values` on `grid` linearly interpolated to `target`, 0 outside."""
    return np.interp(target, grid, values, left=0.0, right=0.0)


def chromaticity(grid: np.ndarray, power: np.ndarray) -> tuple[float, float]:
    """CIE 1931 x, y of a spectrum, summed at 1 nm over 360-830 nm."""
    w, cmf = load("cie_1931_2deg.csv")
    spectrum = on_grid(w, grid, power)

    X, Y, Z = (float(spectrum @ cmf[k]) for k in ("x_bar", "y_bar", "z_bar"))
    return X / (X + Y + Z), Y / (X + Y + Z)


def daylight(temperature: float) -> tuple[np.ndarray, np.ndarray]:
    """CIE daylight at a correlated colour temperature (CIE 015:2018).

    Valid for 4000-7000 K, which covers the illuminants checked here.
    """
    w, s = load("cie_daylight_components.csv")

    x = (-4.6070e9 / temperature**3 + 2.9678e6 / temperature**2
         + 0.09911e3 / temperature + 0.244063)
    y = -3.000 * x * x + 2.870 * x - 0.275

    m = 0.0241 + 0.2562 * x - 0.7341 * y
    m1 = (-1.3515 - 1.7703 * x + 5.9114 * y) / m
    m2 = (0.0300 - 31.4424 * x + 30.0717 * y) / m

    # The standard rounds M1 and M2 to three decimals before use
    return w, s["s0"] + round(m1, 3) * s["s1"] + round(m2, 3) * s["s2"]


# --------------------------------------------------------------------
# Bookkeeping
# --------------------------------------------------------------------


def check_index() -> None:
    index = tomllib.loads((OUT / "index.toml").read_text())["dataset"]
    listed = {entry["file"] for entry in index}
    present = {path.name for path in OUT.glob("*.csv")}

    check("index lists every CSV", listed == present,
          f"{sorted(listed ^ present)}" if listed != present else "")

    cached = {sha256(p): p for p in SOURCES.rglob("*") if p.is_file()}
    for entry in index:
        name = entry["file"]
        if name not in present:
            continue

        header = (OUT / name).read_text().splitlines()[0]
        w, _ = load(name)
        steps = np.unique(np.diff(w))

        ok = (
            header == entry["columns"]
            and len(steps) == 1 and steps[0] > 0
            and entry["kind"] in {"standard", "measured", "model"}
            and entry["sha256"] in cached
        )
        check(f"index entry {name}", ok,
              "" if ok else "columns, grid, kind or source sha256")


# --------------------------------------------------------------------
# CIE
# --------------------------------------------------------------------


def check_cie() -> None:
    w, cmf = load("cie_1931_2deg.csv")

    # `sumOfColumns` of CIE's metadata JSON for this table
    sums = [w.sum(), *(cmf[k].sum() for k in ("x_bar", "y_bar", "z_bar"))]
    published = [280245, 106.865469489595, 106.8569171011719, 106.892251278636]
    check("CIE 1931 column sums equal CIE's metadata",
          np.allclose(sums, published, rtol=0, atol=1e-9))
    check("CIE 1931 y_bar peaks at 555 nm with 1",
          w[cmf["y_bar"].argmax()] == 555 and cmf["y_bar"].max() == 1.0)

    # White points to four decimals, as tabulated in CIE 015
    for name, expected in {
        "cie_illuminant_a.csv": (0.4476, 0.4074),
        "cie_illuminant_d50.csv": (0.3457, 0.3585),
        "cie_illuminant_d55.csv": (0.3324, 0.3474),
        "cie_illuminant_d65.csv": (0.3127, 0.3290),
    }.items():
        grid, spectrum = load(name)
        x, y = chromaticity(grid, spectrum["power"])
        check(f"{name} white point",
              abs(x - expected[0]) < 5e-5 and abs(y - expected[1]) < 5e-5,
              f"x = {x:.4f}, y = {y:.4f}")

    # D55 and D65 rebuilt from S0, S1, S2 (T = nominal × 1.4388 / 1.4380)
    for name, nominal in {"cie_illuminant_d55.csv": 5500,
                          "cie_illuminant_d65.csv": 6500}.items():
        grid, spectrum = load(name)
        w5, rebuilt = daylight(nominal * 1.4388 / 1.4380)
        shared = np.isin(w5, grid)
        worst = np.abs(rebuilt[shared]
                       - on_grid(w5[shared], grid, spectrum["power"])).max()
        check(f"{name} rebuilt from the daylight components",
              worst < 0.05, f"largest difference {worst:.4f} (of 100 at 560)")

    # The 2015 luminous efficiency peaks between two samples
    w, cmf = load("cie_2015_2deg.csv")
    check("CIE 2015 y_bar peaks at 556 nm with ~1",
          w[cmf["y_bar"].argmax()] == 556 and 0.9999 < cmf["y_bar"].max() <= 1,
          f"{cmf['y_bar'].max():.6f}")

    grid, led = load("cie_illuminant_led.csv")
    x, y = chromaticity(grid, led["led_b3"])
    check("CIE LED-B3 is a ~4100 K white",
          abs(x - 0.376) < 2e-3 and abs(y - 0.372) < 2e-3,
          f"x = {x:.4f}, y = {y:.4f}")


# --------------------------------------------------------------------
# Densitometry
# --------------------------------------------------------------------


def check_iso_5_3() -> None:
    peaks = {
        "iso_5_3_status_m.csv": {"r": 640, "g": 540, "b": 450},
        "iso_5_3_status_a.csv": {"r": 620, "g": 530, "b": 440},
        "iso_5_3_status_t.csv": {"r": 600, "g": 530, "b": 460},
        "iso_5_3_visual.csv": {"visual": 570},
    }
    for name, expected in peaks.items():
        w, columns = load(name)
        ok = all(
            np.nanmax(columns[c]) == 5.0 and w[np.nanargmax(columns[c])] == at
            for c, at in expected.items()
        )
        check(f"{name} peaks are 5.000 at {list(expected.values())} nm", ok)

    w, influx = load("iso_5_3_influx.csv")
    check("ISO 5-3 influx spectra are 100 at 560 nm",
          influx["s_h"][w == 560] == 100 and influx["s_a"][w == 560] == 100)

    # S_A is illuminant A to the nearest integer
    grid, a = load("cie_illuminant_a.csv")
    worst = np.abs(influx["s_a"] - on_grid(w, grid, a["power"])).max()
    check("ISO 5-3 S_A is CIE illuminant A, rounded", worst <= 0.5,
          f"largest difference {worst:.2f}")

    # Visual density is defined as V(λ) × S_A (ISO 5-3:2009, 6.1 note 2)
    wv, visual = load("iso_5_3_visual.csv")
    cw, cmf = load("cie_1931_2deg.csv")
    product = on_grid(wv, cw, cmf["y_bar"]) * on_grid(wv, w, influx["s_a"])
    rebuilt = 5.0 + np.log10(product / product.max())
    worst = np.abs(rebuilt - visual["visual"]).max()
    check("ISO 5-3 visual = log10(V × S_A), peak 5", worst < 0.02,
          f"largest difference {worst:.3f}")


def check_apd() -> None:
    w, apd = load("smpte_2065_2_apd.csv")
    check("APD responsivities peak at 1",
          all(apd[c].max() == 1.0 for c in "rgb"),
          "at " + ", ".join(f"{c} {w[apd[c].argmax()]:.0f}" for c in "rgb"))

    w, influx = load("smpte_2065_2_influx.csv")
    check("S_APD is 1 at 560 nm", influx["power"][w == 560] == 1.0)


# --------------------------------------------------------------------
# Illuminants, lamps, targets, cameras, filters
# --------------------------------------------------------------------


def check_iso_7589() -> None:
    w, iso = load("iso_7589_illuminants.csv")
    grid, d55 = load("cie_illuminant_d55.csv")

    worst = np.abs(iso["daylight"] - on_grid(w, grid, d55["power"])).max()
    check("ISO 7589 daylight is CIE D55, rounded", worst <= 0.5,
          f"largest difference {worst:.2f}")

    # Planck's law, relative to 560 nm (c2 = 1.4388e-2 m K)
    exponent = 1.4388e-2 / (3400 * w * 1e-9)
    planck = w**-5.0 / np.expm1(exponent)
    planck *= 100 / planck[w == 560]
    worst = np.abs(iso["photoflood"] - planck).max()
    check("ISO 7589 photoflood is a 3400 K Planckian, rounded", worst < 0.6,
          f"largest difference {worst:.2f}")

    _, lens = load("iso_7589_lens.csv")
    check("ISO standard lens transmittance within 0-1",
          lens["transmittance"].min() >= 0 and lens["transmittance"].max() <= 1)


def check_lamp() -> None:
    w, lamp = load("lamp_xenon_kinoton_75p.csv")
    x, y = chromaticity(w, lamp["power"])
    check("xenon lamp is a near-daylight white",
          lamp["power"].min() > 0 and 0.30 < x < 0.34 and 0.31 < y < 0.36,
          f"x = {x:.4f}, y = {y:.4f}")


def check_target() -> None:
    w, patches = load("target_colorchecker_classic.csv")
    values = np.array(list(patches.values()))
    check("ColorChecker reflectances within 0-1",
          len(patches) == 24 and values.min() > 0 and values.max() < 1)

    # Luminous reflectance of the grey scale under D65
    grid, d65 = load("cie_illuminant_d65.csv")
    cw, cmf = load("cie_1931_2deg.csv")
    weight = on_grid(w, grid, d65["power"]) * on_grid(w, cw, cmf["y_bar"])

    greys = ["white_9_5", "neutral_8", "neutral_6_5", "neutral_5",
             "neutral_3_5", "black_2"]
    Y = [float(weight @ patches[g] / weight.sum()) for g in greys]
    check("ColorChecker grey scale descends from ~0.9 to ~0.03",
          0.85 < Y[0] < 0.95 and 0.025 < Y[-1] < 0.04 and Y == sorted(Y)[::-1],
          "Y = " + ", ".join(f"{v:.3f}" for v in Y))


def check_cameras() -> None:
    for path in sorted(OUT.glob("camera_*.csv")):
        w, camera = load(path.name)
        rgb = np.array([camera[c] for c in "rgb"])
        peaks = [float(w[c.argmax()]) for c in rgb]
        check(f"{path.name} is non-negative with ordered peaks",
              rgb.min() >= 0 and abs(rgb.max() - 1) < 1e-6
              and peaks[0] > peaks[1] > peaks[2],
              "peaks at " + ", ".join(f"{p:.0f}" for p in peaks) + " nm")


def check_filters() -> None:
    for path in sorted(OUT.glob("filter_*.csv")):
        _, filters = load(path.name)
        lowest = min(np.nanmin(v) for v in filters.values())
        check(f"{path.name} densities are positive", lowest > 0,
              f"lowest {lowest:.4f}")

    def mean(name: str, column: str, lo: int, hi: int) -> float:
        w, filters = load(name)
        return float(np.nanmean(filters[column][(w >= lo) & (w <= hi)]))

    # Neutral steps: each 0.3 denser than the one before, in the visible
    nd = [mean("filter_wratten_96_nd.csv", c, 450, 650)
          for c in ("nd_0_3", "nd_0_6", "nd_0_9")]
    check("No. 96 steps are ~0.3 apart", all(
        abs(b - a - 0.3) < 0.05 for a, b in zip(nd, nd[1:])
    ), "mean 450-650 nm: " + ", ".join(f"{v:.3f}" for v in nd))

    # 85N3 is an 85 plus 0.3 neutral
    extra = (mean("filter_wratten_85_series.csv", "w85n3", 600, 700)
             - mean("filter_wratten_85_series.csv", "w85", 600, 700))
    check("85N3 is 85 + ~0.3 at 600-700 nm", abs(extra - 0.3) < 0.03,
          f"{extra:.3f}")

    # A CC filter's name is its peak density ×100 above the base
    for name, column, lo, hi in [
        ("filter_wratten_cc_yellow.csv", "cc50y", 420, 450),
        ("filter_wratten_cc_magenta.csv", "cc50m", 540, 560),
        ("filter_wratten_cc_cyan.csv", "cc50c", 660, 696),
    ]:
        w, filters = load(name)
        peak = float(np.nanmax(filters[column][(w >= lo) & (w <= hi)]))
        base = float(np.nanmin(filters[column]))
        check(f"{column} peaks ~0.5 above its base",
              abs(peak - base - 0.5) < 0.05,
              f"peak {peak:.3f}, base {base:.3f}")

    w, b2 = load("filter_wratten_2b.csv")
    check("2B is opaque at 390 nm and clear from 440 nm",
          b2["density"][w == 390] > 1.0 and b2["density"][w >= 440].max() < 0.1)


def main() -> None:
    check_index()
    check_cie()
    check_iso_5_3()
    check_apd()
    check_iso_7589()
    check_lamp()
    check_target()
    check_cameras()
    check_filters()

    if FAILED:
        sys.exit(f"{len(FAILED)} check(s) failed")
    print("all checks passed")


if __name__ == "__main__":
    main()
