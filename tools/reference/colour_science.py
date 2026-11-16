"""Tables carried by the colour-science package (BSD-3-Clause).

Three things have no free primary file and are taken from colour's
dataset modules, pinned to a release tag:

- ISO 7589:2002 illuminants for sensitometry and the ISO standard
  camera lens;
- a measured xenon cinema projector lamp (Kinoton 75P);
- the BabelColor average of 30 ColorChecker Classic charts, which
  colour redistributes by permission.

The modules are read as text: the dict literals are the data, nothing
of colour is imported or computed. The ColorChecker table is compared
with BabelColor's own spreadsheet, which has three more decimals.
"""

import ast
import io
import zipfile

import xlrd

from common import exact, fetch, write_csv

TAG = "v0.4.7"
RAW = f"https://raw.githubusercontent.com/colour-science/colour/{TAG}/colour/"

BABELCOLOR = (
    "https://babelcolor.com/index_htm_files/ColorChecker_RGB_and_spectra.zip"
)

# ColorChecker Classic patches in chart order → CSV column
PATCHES = {
    "dark skin": "dark_skin",
    "light skin": "light_skin",
    "blue sky": "blue_sky",
    "foliage": "foliage",
    "blue flower": "blue_flower",
    "bluish green": "bluish_green",
    "orange": "orange",
    "purplish blue": "purplish_blue",
    "moderate red": "moderate_red",
    "purple": "purple",
    "yellow green": "yellow_green",
    "orange yellow": "orange_yellow",
    "blue": "blue",
    "green": "green",
    "red": "red",
    "yellow": "yellow",
    "magenta": "magenta",
    "cyan": "cyan",
    "white 9.5 (.05 D)": "white_9_5",
    "neutral 8 (.23 D)": "neutral_8",
    "neutral 6.5 (.44 D)": "neutral_6_5",
    "neutral 5 (.70 D)": "neutral_5",
    "neutral 3.5 (1.05 D)": "neutral_3_5",
    "black 2 (1.5 D)": "black_2",
}


def dataset(module: str, variable: str) -> dict:
    """A `DATA_*` dict literal of a colour dataset module."""
    source = fetch("colour", RAW + module, module.replace("/", "_"))

    for node in ast.parse(source.read_text()).body:
        if isinstance(node, ast.Assign):
            names = [t.id for t in node.targets if isinstance(t, ast.Name)]
        elif isinstance(node, ast.AnnAssign):
            names = [node.target.id]
        else:
            continue

        if variable in names:
            return ast.literal_eval(node.value)

    raise KeyError(f"{variable} is not defined in {module}")


def table(columns: dict[str, dict[int, float]]) -> list[list[str]]:
    """Spectra that share one wavelength grid → CSV rows."""
    grid = sorted(next(iter(columns.values())))
    if any(sorted(spectrum) != grid for spectrum in columns.values()):
        raise ValueError("spectra are not on the same grid")

    return [
        [str(w), *(exact(spectrum[w]) for spectrum in columns.values())]
        for w in grid
    ]


def babelcolor_average() -> dict[str, dict[int, float]]:
    """BabelColor's own average spectra, from its spreadsheet."""
    archive = zipfile.ZipFile(fetch("targets", BABELCOLOR))
    book = xlrd.open_workbook(file_contents=archive.read(archive.namelist()[0]))
    sheet = book.sheet_by_name("spectral_data")

    # Row 1 is the header of the average block: No., name, 380 ... 730
    grid = [int(w) for w in sheet.row_values(1)[2:]]
    return {
        sheet.cell_value(row, 1): dict(zip(grid, sheet.row_values(row)[2:]))
        for row in range(2, 2 + len(PATCHES))
    }


def main() -> None:
    # ----------------------------------------------------------------
    # ISO 7589 illuminants and standard lens
    # ----------------------------------------------------------------

    iso = dataset("colorimetry/datasets/illuminants/sds.py",
                  "DATA_ILLUMINANTS_ISO")
    lens = dataset("characterisation/datasets/lenses/sds.py",
                   "DATA_LENSES_ISO")["ISO Standard Lens"]

    illuminants = {
        "daylight": iso["ISO 7589 Photographic Daylight"],
        "studio_tungsten": iso["ISO 7589 Studio Tungsten"],
        "photoflood": iso["ISO 7589 Photoflood"],
    }
    write_csv("iso_7589_illuminants.csv",
              ",".join(["wavelength_nm", *illuminants]), table(illuminants))
    write_csv("iso_7589_lens.csv", "wavelength_nm,transmittance",
              table({"transmittance": lens}))

    # The sensitometric illuminants are these times the lens: not stored
    for name, spectrum in illuminants.items():
        title = name.replace("_", " ").title()
        sensitometric = iso[f"ISO 7589 Sensitometric {title}"]
        worst = max(abs(spectrum[w] * lens[w] - sensitometric[w]) for w in lens)
        if worst > 5e-3:
            raise ValueError(f"sensitometric {name} is not {name} × lens")
    print("check  iso_7589: sensitometric illuminants = illuminant × lens")

    # ----------------------------------------------------------------
    # Xenon projector lamp
    # ----------------------------------------------------------------

    lamps = dataset("colorimetry/datasets/light_sources/sds.py",
                    "DATA_LIGHT_SOURCES_COMMON")
    write_csv("lamp_xenon_kinoton_75p.csv", "wavelength_nm,power",
              table({"power": lamps["Kinoton 75P"]}))

    # ----------------------------------------------------------------
    # ColorChecker Classic
    # ----------------------------------------------------------------

    carried = dataset("characterisation/datasets/colour_checkers/sds.py",
                      "DATA_BABELCOLOR_AVERAGE")
    patches = {column: carried[name] for name, column in PATCHES.items()}
    write_csv("target_colorchecker_classic.csv",
              ",".join(["wavelength_nm", *patches]), table(patches))

    original = babelcolor_average()
    worst = max(
        abs(carried[name][w] - original[name][w])
        for name in PATCHES
        for w in carried[name]
    )
    if worst > 5.01e-4:
        raise ValueError(f"colour and BabelColor differ by {worst}")
    print(f"check  target_colorchecker_classic.csv: BabelColor's "
          f"spreadsheet agrees within {worst:.6f}")


if __name__ == "__main__":
    main()
