"""Digital camera spectral sensitivities, for camera scanning.

Source: `rawtoaces-data` of the Academy Software Foundation
(Apache-2.0), the camera database of the RAW to ACES utility:
relative R, G, B sensitivities on 380-780 nm in 5 nm steps, one JSON
per camera. The repository is pinned to a commit.

The Canon EOS 5D Mark II is also in the database of Jiang et al.,
"What is the Space of Spectral Sensitivity Functions for Digital Color
Cameras?" (WACV 2013): an independent measurement of another body, on
400-720 nm in 10 nm steps. The run ends by comparing the two.
"""

import json

import numpy as np

from common import fetch, short, write_csv

COMMIT = "e9b8503cf8a0641f40e5345d9757bde60c15f423"
RAW = (
    "https://raw.githubusercontent.com/AcademySoftwareFoundation/"
    f"rawtoaces-data/{COMMIT}/data/camera/"
)

JIANG = "https://www.gujinwei.org/research/camspec/camspec_database.txt"

# rawtoaces-data file stem → output CSV
CAMERAS = {
    "Canon_EOS_5D_Mark_II": "camera_canon_eos_5d_mark_ii.csv",
    "Canon_EOS_R5": "camera_canon_eos_r5.csv",
    "Nikon_D850": "camera_nikon_d850.csv",
    "Sony_ILCE-7RM4": "camera_sony_ilce_7rm4.csv",
    "Fujifilm_GFX_100": "camera_fujifilm_gfx_100.csv",
}


def sensitivities(stem: str) -> dict[int, list[float]]:
    """Wavelength → [r, g, b] of one rawtoaces-data camera."""
    path = fetch("cameras", f"{RAW}{stem}_380_780_5.json")
    document = json.loads(path.read_text())
    spectral = document["spectral_data"]

    if spectral["index"]["main"] != ["R", "G", "B"]:
        raise ValueError(f"{stem}: channels are not R, G, B")

    return {int(w): rgb for w, rgb in spectral["data"]["main"].items()}


def jiang(camera: str) -> dict[int, list[float]]:
    """One camera of Jiang et al.: name line, then r, g, b lines."""
    lines = fetch("cameras", JIANG).read_text().splitlines()
    start = lines.index(camera)

    r, g, b = (
        [float(v) for v in line.split()]
        for line in lines[start + 1:start + 4]
    )
    return {400 + 10 * i: list(rgb) for i, rgb in enumerate(zip(r, g, b))}


def compare(ours: dict[int, list[float]], theirs: dict[int, list[float]]):
    """Largest difference of two measurements on their common grid.

    Every channel is scaled to peak 1 first: the two sources balance
    the channels against each other differently.
    """
    grid = sorted(set(ours) & set(theirs))
    a = np.array([ours[w] for w in grid])
    b = np.array([theirs[w] for w in grid])

    return float(np.abs(a / a.max(axis=0) - b / b.max(axis=0)).max())


def main() -> None:
    for stem, name in CAMERAS.items():
        camera = sensitivities(stem)
        rows = [
            [str(w), *(short(v) for v in camera[w])]
            for w in sorted(camera)
        ]
        write_csv(name, "wavelength_nm,r,g,b", rows)

    worst = compare(sensitivities("Canon_EOS_5D_Mark_II"),
                    jiang("Canon 5DMarkII"))
    print(f"check  camera_canon_eos_5d_mark_ii.csv: Jiang et al. 2013 "
          f"differs by at most {worst:.3f} of each channel's peak")


if __name__ == "__main__":
    main()
