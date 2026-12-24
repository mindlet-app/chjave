"""Exporte les couleurs du kit et le signe vers l'extension de navigateur.

    python3 export_browser_assets.py

Écrit dans browser/extension :
  - tokens.css : une variable par rôle, en clair et en sombre ;
  - icons/ : le signe sur sa plaque Myrte, comme l'icône de l'app, dessiné au pixel près.
À relancer quand une couleur change dans kit.py.
"""
import os
import struct
import zlib

from kit import DARK, HERE, LAIT, LAVANDE, LIGHT, MYRTE

EXTENSION = os.path.join(HERE, "..", "browser", "extension")

# variable CSS -> nom dans le kit
ROLES = {
    "paper": "bg", "surface": "surface", "hairline": "line",
    "ink": "ink", "ink-2": "text2", "ink-3": "text3",
    "highlight": "accent", "on-highlight": "on_accent", "danger": "danger",
}

# Côté de l'icône -> (marge, trait, côté du carré). La grille du signe est de 8 unités : trait 2u, carré 2u,
# porte 2u. À 16 px une unité vaudrait 1,5 px : le carré et la porte prennent 4 px, pour rester nets.
ICONS = {16: (2, 3, 4), 32: (4, 6, 6), 48: (8, 8, 8), 128: (16, 24, 24)}


def tokens():
    def block(theme, indent):
        return "".join(f"{indent}--{name}: {getattr(theme, role)};\n" for name, role in ROLES.items())

    return (
        "/* Written by design/export_browser_assets.py from design/kit.py. Do not edit. */\n"
        ":root {\n  color-scheme: light dark;\n" + block(LIGHT, "  ") + "}\n\n"
        "@media (prefers-color-scheme: dark) {\n  :root {\n" + block(DARK, "    ") + "  }\n}\n"
    )


def rgb(hexa):
    return bytes(int(hexa[i:i + 2], 16) for i in (1, 3, 5))


def icon(size):
    margin, stroke, heart = ICONS[size]
    plate, c, square = rgb(MYRTE), rgb(LAIT), rgb(LAVANDE)
    side = size - 2 * margin
    door = range((side - heart) // 2, (side + heart) // 2)
    rows = []
    for y in range(size):
        row = b"\0"  # aucun filtre PNG
        for x in range(size):
            u, v = x - margin, y - margin
            colour = plate
            if 0 <= u < side and 0 <= v < side:
                edge = min(u, v, side - 1 - u, side - 1 - v) < stroke
                in_door = v in door and u >= side - stroke
                if edge and not in_door:
                    colour = c
                elif u in door and v in door:
                    colour = square
            row += colour
        rows.append(row)
    return png(size, b"".join(rows))


def png(size, rows):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def main():
    with open(os.path.join(EXTENSION, "tokens.css"), "w") as f:
        f.write(tokens())
    os.makedirs(os.path.join(EXTENSION, "icons"), exist_ok=True)
    for size in ICONS:
        with open(os.path.join(EXTENSION, "icons", f"{size}.png"), "wb") as f:
            f.write(icon(size))
    print("browser/extension : tokens.css, icons/")


if __name__ == "__main__":
    main()
