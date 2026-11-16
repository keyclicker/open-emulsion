"""CIE observers and illuminants, from CIE's own data tables.

https://cie.co.at/data-tables publishes each table as a CSV with a DOI
and a metadata JSON (licence CC BY-SA 4.0, sha256 of the CSV). The
tables are copied as they are: native grid, published digits.
"""

from common import fetch, plain, write_csv

BASE = "https://files.cie.co.at/Publications-datasets/"

# source CSV → (output CSV, columns)
TABLES = {
    "CIE_xyz_1931_2deg.csv": (
        "cie_1931_2deg.csv",
        "wavelength_nm,x_bar,y_bar,z_bar",
    ),
    "CIE_cfb_stv_2deg.csv": (
        "cie_2015_2deg.csv",
        "wavelength_nm,x_bar,y_bar,z_bar",
    ),
    "CIE_illum_Dxx_comp.csv": (
        "cie_daylight_components.csv",
        "wavelength_nm,s0,s1,s2",
    ),
    "CIE_std_illum_A_1nm.csv": (
        "cie_illuminant_a.csv",
        "wavelength_nm,power",
    ),
    "CIE_std_illum_D50.csv": (
        "cie_illuminant_d50.csv",
        "wavelength_nm,power",
    ),
    "CIE_illum_D55.csv": (
        "cie_illuminant_d55.csv",
        "wavelength_nm,power",
    ),
    "CIE_std_illum_D65.csv": (
        "cie_illuminant_d65.csv",
        "wavelength_nm,power",
    ),
    "CIE_illum_LEDs.csv": (
        "cie_illuminant_led.csv",
        "wavelength_nm,led_b1,led_b2,led_b3,led_b4,led_b5,"
        "led_bh1,led_rgb1,led_v1,led_v2",
    ),
}


def main() -> None:
    for source, (name, columns) in TABLES.items():
        text = fetch("cie", BASE + source).read_text()

        # The files have no header row
        rows = [
            [plain(cell) for cell in line.split(",")]
            for line in text.splitlines()
            if line.strip()
        ]
        write_csv(name, columns, rows)


if __name__ == "__main__":
    main()
