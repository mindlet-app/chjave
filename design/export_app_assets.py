"""Exporte les couleurs et les icônes du kit vers l'app : une seule source de style.

    python3 export_app_assets.py

Écrit dans app/Sources/Chjave/Assets.xcassets :
  - une couleur par rôle (Paper, Ink…), en clair et en sombre ;
  - Accents/<accent>/ : les trois rôles de l'accent (Highlight, OnHighlight,
    HighlightOnInverse) pour chaque accent des réglages ; l'app lit le choisi ;
  - Icons/ : une icône SVG par nom du kit, teintable (« template »).
Xcode en tire des symboles Swift : Color.paper, Image(.Icons.search).
À relancer quand une couleur ou une icône change dans kit.py.
"""
import json
import os
import shutil

from kit import ACCENTS, DARK, HERE, ICONS, LAIT, LIGHT, NUIT

ASSETS = os.path.join(HERE, "..", "app", "Sources", "Chjave", "Assets.xcassets")
INFO = {"author": "xcode", "version": 1}

# nom dans l'app -> nom dans le kit
COLOURS = {
    "Paper": "bg", "Surface": "surface", "Hairline": "line",
    "Ink": "ink", "SecondaryInk": "text2", "TertiaryInk": "text3",
    "Danger": "danger", "Warning": "warn",
    "Inverse": "inv", "OnInverse": "on_inv", "OnInverseSecondary": "on_inv2",
    "Scrim": "scrim", "Island": "island",
}
# Ces noms du kit sont des mots réservés de Swift.
RENAMED = {"return": "returnKey", "import": "importFile", "export": "exportFile"}


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(data, f, indent=2)
        f.write("\n")


def colour(hexa):
    r, g, b = hexa[1:3], hexa[3:5], hexa[5:7]
    return {"color-space": "srgb", "components": {"red": "0x" + r, "green": "0x" + g, "blue": "0x" + b, "alpha": "1.000"}}


def colourset(folder, light, dark):
    write(os.path.join(folder, "Contents.json"), {
        "colors": [
            {"idiom": "universal", "color": colour(light)},
            {"idiom": "universal", "appearances": [{"appearance": "luminosity", "value": "dark"}], "color": colour(dark)},
        ],
        "info": INFO,
    })


def main():
    for name, role in COLOURS.items():
        colourset(os.path.join(ASSETS, name + ".colorset"), getattr(LIGHT, role), getattr(DARK, role))

    # On the orange of a reminder, ink stays dark in both modes: 6.9:1.
    colourset(os.path.join(ASSETS, "OnWarning.colorset"), NUIT, NUIT)

    # The accent follows the background that carries it: deep on light, pastel on dark.
    accents = os.path.join(ASSETS, "Accents")
    shutil.rmtree(accents, ignore_errors=True)
    for old in ("Highlight", "OnHighlight", "HighlightOnInverse"):
        shutil.rmtree(os.path.join(ASSETS, old + ".colorset"), ignore_errors=True)
    write(os.path.join(accents, "Contents.json"), {"info": INFO})
    for accent, (deep, pastel) in ACCENTS.items():
        folder = os.path.join(accents, accent)
        write(os.path.join(folder, "Contents.json"), {"info": INFO, "properties": {"provides-namespace": True}})
        colourset(os.path.join(folder, "Highlight.colorset"), deep, pastel)
        colourset(os.path.join(folder, "OnHighlight.colorset"), LAIT, NUIT)
        colourset(os.path.join(folder, "HighlightOnInverse.colorset"), pastel, deep)

    icons = os.path.join(ASSETS, "Icons")
    shutil.rmtree(icons, ignore_errors=True)
    write(os.path.join(icons, "Contents.json"), {"info": INFO, "properties": {"provides-namespace": True}})
    for kit_name, path in ICONS.items():
        name = RENAMED.get(kit_name, kit_name)
        folder = os.path.join(icons, name + ".imageset")
        write(os.path.join(folder, "Contents.json"), {
            "images": [{"filename": name + ".svg", "idiom": "universal"}],
            "info": INFO,
            "properties": {"preserves-vector-representation": True, "template-rendering-intent": "template"},
        })
        with open(os.path.join(folder, name + ".svg"), "w") as f:
            f.write('<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">'
                    f'<path d="{path}" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/>'
                    "</svg>\n")
    print(len(COLOURS), "couleurs,", len(ACCENTS), "accents,", len(ICONS), "icônes ->", os.path.normpath(ASSETS))


if __name__ == "__main__":
    main()
