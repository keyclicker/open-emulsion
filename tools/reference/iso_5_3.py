"""ISO 5-3 spectral products: status M, A, T, visual; influx spectra.

ISO 5-3 is not free. The tables below are transcribed from the US
adoption of ISO 5-3:1995 (ANSI/ISO 5-3-1995, ANSI/NAPM IT2.18-1996),
which Public.Resource.Org publishes because 36 CFR 1238.14 incorporates
it by reference. The file is a scan: every table was read off the page
image and compared with the scan's text layer.

ISO 5-3:2009 kept these 10 nm tables: "the relative (normalized to the
peak value) values for the spectral products have not changed [...]
These data are still considered to be the primary definition of the
spectral products" (Introduction, 0.3).

Values are log10 spectral products, peak normalized to 5.000, as
printed. `-` is a blank cell, `<` is a cell printed "< 1,000"; both
become empty cells. The slopes that continue status M and A beyond the
printed values are not expanded here: `index.toml` quotes them.

The run ends with a cross-check against python-colormath (BSD-3),
which carries the same tables as linear products with a peak of 100.
"""

import re

from common import fetch, write_csv

SCAN = "https://law.resource.org/pub/us/cfr/ibr/001/aimm.it2.18.1996.pdf"

COLORMATH = (
    "https://raw.githubusercontent.com/gtaylor/python-colormath/"
    "master/colormath/density_standards.py"
)

# --------------------------------------------------------------------
# Table 1: ISO densitometer influx spectra (normalized to 100 at 560)
# --------------------------------------------------------------------

INFLUX = """
nm   s_h  s_a
340    4    4
350    5    5
360    6    6
370    8    8
380   10   10
390   12   12
400   15   15
410   18   18
420   21   21
430   25   25
440   29   29
450   33   33
460   38   38
470   43   43
480   48   48
490   54   54
500   60   60
510   66   66
520   72   72
530   79   79
540   86   86
550   93   93
560  100  100
570  107  107
580  111  114
590  115  122
600  116  129
610  119  136
620  117  144
630  113  151
640  107  158
650  102  165
660   96  172
670   89  179
680   80  185
690   72  192
700   62  198
710   53  204
720   45  210
730   37  216
740   31  222
750   24  227
760   19  232
770   15  237
"""

# --------------------------------------------------------------------
# Table 2: visual density (types 1 and 2 are not transcribed)
# --------------------------------------------------------------------

VISUAL = """
nm   visual
400  <
410  1.322
420  1.914
430  2.447
440  2.811
450  3.090
460  3.346
470  3.582
480  3.818
490  4.041
500  4.276
510  4.513
520  4.702
530  4.825
540  4.905
550  4.957
560  4.989
570  5.000
580  4.989
590  4.956
600  4.902
610  4.827
620  4.731
630  4.593
640  4.433
650  4.238
660  4.013
670  3.749
680  3.490
690  3.188
700  2.901
710  2.622
720  2.334
730  2.041
740  1.732
750  1.431
760  1.146
770  <
"""

# --------------------------------------------------------------------
# Table 3: status A (colour positives)
# --------------------------------------------------------------------

STATUS_A = """
nm   b      g      r
420  3.602  -      -
430  4.819  -      -
440  5.000  -      -
450  4.912  -      -
460  4.620  -      -
470  4.040  -      -
480  2.989  -      -
490  1.566  -      -
500  0.165  1.650  -
510  -      3.822  -
520  -      4.782  -
530  -      5.000  -
540  -      4.906  -
550  -      4.644  -
560  -      4.221  -
570  -      3.609  -
580  -      2.766  -
590  -      1.579  -
600  -      -      2.568
610  -      -      4.638
620  -      -      5.000
630  -      -      4.871
640  -      -      4.604
650  -      -      4.286
660  -      -      3.900
670  -      -      3.551
680  -      -      3.165
690  -      -      2.776
700  -      -      2.383
710  -      -      1.970
720  -      -      1.551
730  -      -      1.141
740  -      -      0.741
750  -      -      0.341
"""

# --------------------------------------------------------------------
# Table 4: status M (colour negatives)
# --------------------------------------------------------------------

STATUS_M = """
nm   b      g      r
410  2.103  -      -
420  4.111  -      -
430  4.632  -      -
440  4.871  -      -
450  5.000  -      -
460  4.955  -      -
470  4.743  1.152  -
480  4.343  2.207  -
490  3.743  3.156  -
500  2.990  3.804  -
510  1.852  4.272  -
520  -      4.626  -
530  -      4.872  -
540  -      5.000  -
550  -      4.995  -
560  -      4.818  -
570  -      4.458  -
580  -      3.915  -
590  -      3.172  -
600  -      2.239  -
610  -      1.070  -
620  -      -      2.109
630  -      -      4.479
640  -      -      5.000
650  -      -      4.899
660  -      -      4.578
670  -      -      4.252
680  -      -      3.875
690  -      -      3.491
700  -      -      3.099
710  -      -      2.687
720  -      -      2.269
730  -      -      1.859
740  -      -      1.449
750  -      -      1.054
760  -      -      0.654
770  -      -      0.254
"""

# --------------------------------------------------------------------
# Table 5: status T (graphic arts, wide band)
# --------------------------------------------------------------------

STATUS_T = """
nm   b      g      r
340  <      -      -
350  1.000  -      -
360  1.301  -      -
370  2.000  -      -
380  2.477  -      -
390  3.176  -      -
400  3.778  -      -
410  4.230  -      -
420  4.602  -      -
430  4.778  -      -
440  4.914  -      -
450  4.973  -      -
460  5.000  -      -
470  4.987  <      -
480  4.929  3.000  -
490  4.813  3.699  -
500  4.602  4.447  -
510  4.255  4.833  -
520  3.699  4.964  -
530  2.301  5.000  -
540  1.602  4.944  -
550  <      4.820  -
560  -      4.623  <
570  -      4.342  1.778
580  -      3.954  2.653
590  -      3.398  4.477
600  -      2.845  5.000
610  -      1.954  4.929
620  -      1.000  4.740
630  -      <      4.398
640  -      -      4.000
650  -      -      3.699
660  -      -      3.176
670  -      -      2.699
680  -      -      2.477
690  -      -      2.176
700  -      -      1.699
710  -      -      1.000
720  -      -      <
"""

# output CSV → (table, python-colormath arrays in column order)
TABLES = {
    "iso_5_3_influx.csv": (INFLUX, None),
    "iso_5_3_visual.csv": (VISUAL, ["ISO_VISUAL"]),
    "iso_5_3_status_a.csv": (
        STATUS_A,
        ["ANSI_STATUS_A_BLUE", "ANSI_STATUS_A_GREEN", "ANSI_STATUS_A_RED"],
    ),
    "iso_5_3_status_m.csv": (
        STATUS_M,
        ["ANSI_STATUS_M_BLUE", "ANSI_STATUS_M_GREEN", "ANSI_STATUS_M_RED"],
    ),
    "iso_5_3_status_t.csv": (
        STATUS_T,
        ["ANSI_STATUS_T_BLUE", "ANSI_STATUS_T_GREEN", "ANSI_STATUS_T_RED"],
    ),
}


# The one cell where python-colormath is not the printed table: status A
# blue at 480 nm is printed 2,989 (linear 0.975); its copy has 0.79,
# i.e. 2,898. The scan is unambiguous, so the printed value stands.
DISPUTED = {("iso_5_3_status_a.csv", 480, "b")}


def parse(table: str) -> tuple[list[str], list[list[str]]]:
    """Transcribed table → (column names, rows with a value)."""
    header, *lines = [line.split() for line in table.strip().splitlines()]

    rows = [
        ["" if cell in {"-", "<"} else cell for cell in line]
        for line in lines
    ]
    return header[1:], [row for row in rows if any(row[1:])]


def colormath_arrays(path) -> dict[str, list[float]]:
    """python-colormath's arrays: 10 nm steps from 340 nm, peak 100."""
    arrays = {}
    pattern = r"^([A-Z_0-9]+) = array\(\s*\((.*?)\)\s*\)"

    for name, body in re.findall(pattern, path.read_text(), re.S | re.M):
        arrays[name] = [float(v) for v in body.split(",") if v.strip()]

    return arrays


def cross_check(name: str, header: list[str], rows: list[list[str]],
                carried: list[list[float]]) -> None:
    """Compare a table with python-colormath's 2-decimal linear copy."""
    worst = 0.0
    for wavelength, *cells in rows:
        for column, cell, array in zip(header, cells, carried):
            if cell == "" or (name, int(wavelength), column) in DISPUTED:
                continue

            ours = 10.0 ** (float(cell) - 3.0)
            theirs = array[(int(wavelength) - 340) // 10]
            worst = max(worst, abs(ours - theirs))

    # 0.005 is the rounding of the 2-decimal copy
    if worst > 0.0051:
        raise ValueError(f"{name}: differs from python-colormath by {worst}")
    print(f"check  {name}: python-colormath agrees within {worst:.4f} of 100")


def main() -> None:
    fetch("iso5", SCAN)
    carried = colormath_arrays(fetch("iso5", COLORMATH))

    for name, (table, arrays) in TABLES.items():
        header, rows = parse(table)
        if arrays:
            cross_check(name, header, rows,
                        [carried[a] for a in arrays])

        # The standard prints blue, green, red; the repo order is r, g, b
        if header == ["b", "g", "r"]:
            header = ["r", "g", "b"]
            rows = [[w, r, g, b] for w, b, g, r in rows]

        write_csv(name, ",".join(["wavelength_nm", *header]), rows)


if __name__ == "__main__":
    main()
