#!/usr/bin/env python3
"""L'identité étendue de Chjave : logotype, formats du logo, icônes web, palette et tokens.

    python3 design/brand/build_identity.py

`build_brand.py` dessine le signe. Ce script en tire tout le reste, sur la même grille de 8 unités :

  design/brand/identity/logo/    logotype, signe + nom empilés, versions une couleur (SVG, et PNG @1x @2x @4x)
  design/brand/identity/icons/   favicon, icônes d'écran d'accueil, avatar
  design/brand/identity/color/   tokens.css et tokens.json (format Design Tokens du W3C)
  website/public/                les mêmes fichiers, ceux que le site sert
  website/src/styles/tokens.css  les tokens du site
  website/src/lib/glyphs.ts      les tracés du logotype, pour le dessiner en 3D

Demande `rsvg-convert` et `magick`. Les couleurs viennent de kit.py : aucune n'est recopiée ici.
"""
import json
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
from build_brand import HEART, N, ROOT, c_outline, write  # noqa: E402
from kit import DARK, LAIT, LAVANDE, LIGHT, MYRTE, NUIT  # noqa: E402

OUT = os.path.join(HERE, "identity")
SITE = os.path.join(ROOT, "website")

# ---------------------------------------------------------------- le logotype
# Toutes les lettres ont la hauteur du signe (8u) et son trait (2u). L'écart est de 1u : la moitié du trait.
# Le C est le signe lui-même. Le V est la seule lettre à pans : 45°, même épaisseur mesurée d'équerre
# (2u × √2 = 2,83u à la verticale). Il dessine un écusson.
GAP = 1
D = 2 * 2 ** 0.5
GLYPHS = [
    ("C", 8, [[(x, y) for x, y in c_outline(1)]]),
    ("H", 8, [[(0, 0), (2, 0), (2, 3), (6, 3), (6, 0), (8, 0), (8, 8), (6, 8), (6, 5), (2, 5), (2, 8), (0, 8)]]),
    ("J", 6, [[(4, 0), (6, 0), (6, 8), (0, 8), (0, 5), (2, 5), (2, 6), (4, 6)]]),
    ("A", 8, [[(0, 0), (8, 0), (8, 8), (6, 8), (6, 6), (2, 6), (2, 8), (0, 8)], [(2, 2), (2, 4), (6, 4), (6, 2)]]),
    ("V", 8, [[(0, 0), (2, 0), (2, 6 - D), (4, 8 - D), (6, 6 - D), (6, 0), (8, 0), (8, 4), (4, 8), (0, 4)]]),
    ("E", 7, [[(0, 0), (7, 0), (7, 2), (2, 2), (2, 3), (6, 3), (6, 5), (2, 5), (2, 6), (7, 6), (7, 8), (0, 8)]]),
]
WIDTH = sum(w for _, w, _ in GLYPHS) + GAP * (len(GLYPHS) - 1)     # 50u


def f(v):
    return f"{v:.3f}".rstrip("0").rstrip(".")


def path(contours, u, ox=0.0, oy=0.0):
    return "".join("M" + "L".join(f"{f(ox + x * u)} {f(oy + y * u)}" for x, y in c) + "Z" for c in contours)


def logotype_shapes(u, ink, heart, ox=0.0, oy=0.0):
    out, x = [], ox
    for _, w, contours in GLYPHS:
        out.append(f'<path d="{path(contours, u, x, oy)}" fill="{ink}" fill-rule="evenodd"/>')
        x += (w + GAP) * u
    h0 = (N - HEART) / 2 * u
    out.append(f'<rect x="{f(ox + h0)}" y="{f(oy + h0)}" width="{f(HEART * u)}" height="{f(HEART * u)}" fill="{heart}"/>')
    return out


def mark_shapes(u, ink, heart, ox=0.0, oy=0.0):
    h0 = (N - HEART) / 2 * u
    return [f'<path d="{path([c_outline(1)], u, ox, oy)}" fill="{ink}"/>',
            f'<rect x="{f(ox + h0)}" y="{f(oy + h0)}" width="{f(HEART * u)}" height="{f(HEART * u)}" fill="{heart}"/>']


def svg(w, h, shapes, bg=None, extra=""):
    if bg:
        shapes = [f'<rect width="{f(w)}" height="{f(h)}" fill="{bg}"/>', *shapes]
    body = "\n  ".join(shapes)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{f(w)}" height="{f(h)}" viewBox="0 0 {f(w)} {f(h)}" '
            f'role="img" aria-label="Chjave">\n  {extra}{body}\n</svg>\n')


INKS = {"on-light": (NUIT, MYRTE), "on-dark": (LAIT, LAVANDE), "black": ("#000000", "#000000"),
        "white": ("#FFFFFF", "#FFFFFF")}


def png(src, dst, width):
    subprocess.run(["rsvg-convert", "-w", str(width), src, "-o", dst], check=True)


def export_logo():
    folder = os.path.join(OUT, "logo")
    u = 16
    for name, (ink, heart) in INKS.items():
        files = {
            "mark": svg(N * u, N * u, mark_shapes(u, ink, heart)),
            "logotype": svg(WIDTH * u, N * u, logotype_shapes(u, ink, heart)),
            # Empilé : le signe à 3 fois la taille du logotype, un trait (2u du signe) d'écart, l'axe du signe au milieu.
            "stacked": svg(WIDTH * u, (24 + 6 + 8) * u, [
                *mark_shapes(3 * u, ink, heart, (WIDTH - 24) / 2 * u, 0),
                *logotype_shapes(u, ink, ink, 0, 30 * u)]),
        }
        for kind, text in files.items():
            base = os.path.join(folder, f"chjave-{kind}-{name}")
            write(base + ".svg", text)
            w = {"mark": 256, "logotype": 800, "stacked": 800}[kind]
            for k in (1, 2, 4):
                png(base + ".svg", f"{base}@{k}x.png", w * k)


def export_icons():
    folder = os.path.join(OUT, "icons")
    # Le favicon : u = 2 px à 16 px, chaque bord sur un pixel entier. Il suit le thème du navigateur.
    style = (f"<style>.i{{fill:{NUIT}}}.h{{fill:{MYRTE}}}@media (prefers-color-scheme:dark)"
             f"{{.i{{fill:{LAIT}}}.h{{fill:{LAVANDE}}}}}</style>\n  ")
    fav = svg(32, 32, mark_shapes(4, "I", "H"), extra=style).replace('fill="I"', 'class="i"').replace('fill="H"', 'class="h"')
    write(os.path.join(folder, "favicon.svg"), fav)
    # Les icônes pleines reprennent celle de l'app : fond Myrte, le signe à la moitié de la largeur.
    side = 1024
    u = side / 2 / N
    app = os.path.join(folder, "app-icon.svg")
    write(app, svg(side, side, mark_shapes(u, LAIT, LAVANDE, side / 4, side / 4), bg=MYRTE))
    for name, px in [("apple-touch-icon", 180), ("icon-192", 192), ("icon-512", 512), ("avatar-1024", 1024)]:
        png(app, os.path.join(folder, name + ".png"), px)
    small = os.path.join(folder, "favicon-small.svg")
    write(small, svg(32, 32, mark_shapes(4, NUIT, MYRTE), bg=LAIT))
    sizes = []
    for px in (16, 32, 48):
        sizes.append(os.path.join(folder, f"favicon-{px}.png"))
        png(small, sizes[-1], px)
    subprocess.run(["magick", *sizes, os.path.join(folder, "favicon.ico")], check=True)
    for p in [small, *sizes]:
        os.remove(p)


# ---------------------------------------------------------------- la couleur
def scale(hexa):
    raw = subprocess.run(["brand-math", "scale", hexa, "--json"], check=True, capture_output=True, text=True).stdout
    data = json.loads(raw)
    steps = data if isinstance(data, list) else data.get("steps") or data.get("scale")
    if isinstance(steps, dict):
        return {int(k): (v if isinstance(v, str) else v["hex"]) for k, v in steps.items()}
    return {int(s["step"]): s["hex"] for s in steps}


NAMED = {"nuit": NUIT, "lait": LAIT, "myrte": MYRTE, "lavande": LAVANDE,
         "carte": LIGHT.surface, "grille": LIGHT.line, "gris": LIGHT.text2,
         "nuit-2": DARK.surface, "nuit-3": DARK.line, "brume": DARK.text2, "signal": LIGHT.warn, "brique": LIGHT.danger}
EASE = {"door": [0.76, 0, 0.24, 1], "out": [0.16, 1, 0.3, 1]}


def export_tokens():
    violet = scale(MYRTE)
    css = ["/* Écrit par design/brand/build_identity.py. Ne pas modifier à la main. */", ":root {"]
    css += [f"  --{k}: {v};" for k, v in NAMED.items()]
    css += [f"  --violet-{k}: {v};" for k, v in violet.items()]
    css += ["  --u: 8px;"]
    css += [f"  --ease-{k}: cubic-bezier({', '.join(map(str, v))});" for k, v in EASE.items()]
    text = "\n".join([*css, "}", ""])
    write(os.path.join(OUT, "color", "tokens.css"), text)
    write(os.path.join(SITE, "src", "styles", "tokens.css"), text)
    tokens = {
        "color": {"$type": "color", **{k: {"$value": v} for k, v in NAMED.items()},
                  "violet": {str(k): {"$value": v} for k, v in violet.items()}},
        "dimension": {"$type": "dimension", "unit": {"$value": {"value": 8, "unit": "px"}}},
        "easing": {"$type": "cubicBezier", **{k: {"$value": v} for k, v in EASE.items()}},
    }
    write(os.path.join(OUT, "color", "tokens.json"), json.dumps(tokens, indent=2, ensure_ascii=False) + "\n")


def export_site():
    glyphs = [{"letter": n, "width": w, "contours": [[[round(x, 4), round(y, 4)] for x, y in c] for c in cs]}
              for n, w, cs in GLYPHS]
    write(os.path.join(SITE, "src", "lib", "glyphs.ts"),
          "// Écrit par design/brand/build_identity.py. Ne pas modifier à la main.\n"
          "export type Glyph = { letter: string; width: number; contours: [number, number][][] };\n\n"
          f"export const GAP = {GAP};\nexport const WIDTH = {WIDTH};\n"
          f"export const GLYPHS: Glyph[] = {json.dumps(glyphs)};\n")
    public = os.path.join(SITE, "public")
    for name in ("favicon.svg", "favicon.ico", "apple-touch-icon.png", "icon-192.png", "icon-512.png"):
        shutil.copy(os.path.join(OUT, "icons", name), os.path.join(public, name))
    # L'archive que la page « Marque » donne à télécharger
    kit = os.path.join(public, "brand")
    shutil.rmtree(kit, ignore_errors=True)
    os.makedirs(kit)
    archive = shutil.make_archive(os.path.join(HERE, "chjave-identity"), "zip", OUT)
    shutil.move(archive, os.path.join(kit, "chjave-identity.zip"))


if __name__ == "__main__":
    os.makedirs(os.path.join(SITE, "public"), exist_ok=True)
    for sub in ("logo", "icons", "color"):
        os.makedirs(os.path.join(OUT, sub), exist_ok=True)
    export_logo()
    export_icons()
    export_tokens()
    export_site()
    print(f"logotype {WIDTH}u × {N}u · {sum(len(fs) for _, _, fs in os.walk(OUT))} fichiers dans {os.path.relpath(OUT, ROOT)}")
