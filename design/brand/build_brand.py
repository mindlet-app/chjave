#!/usr/bin/env python3
"""Le signe de Chjave, son icône d'app et leurs fichiers, construits à partir d'une seule unité.

    python3 design/brand/build_brand.py

Le signe : un C carré, épais, qui garde un carré violet. Le C est le coffre (et l'initiale). Le carré est le
secret : c'est le même carré violet qui dit « tu es ici, voilà ce qui va partir » dans l'interface. La porte,
à droite, a exactement sa hauteur : c'est la seule sortie, et c'est la clé (chjave, en corse) qui l'ouvre.

Tout tient sur une grille de 8 unités : trait 2u, contre-forme 4u, carré 2u, porte 2u. À 16 px, u = 2 px :
chaque bord tombe sur un pixel entier.

Ce script écrit :
  design/brand/chjave-mark*.svg            le signe (clair, sombre, une couleur)
  design/brand/chjave-lockup*.svg          le signe et le nom
  design/brand/chjave_master.vectorcraft   le fichier maître (signe, construction, zone de protection,
                                           versions de couleur, signe + nom, icône), et son .pdf
  design/brand/sheets/*.png                chaque plan de travail du maître, pour relire
  app/Sources/Chjave/AppIcon.icon          l'icône de l'app, au format Icon Composer d'Apple
Les couleurs viennent de kit.py : rien n'est recopié ici.
"""
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from kit import LAIT, LAVANDE, MYRTE, NUIT  # noqa: E402

ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
APP = os.path.join(ROOT, "app", "Sources", "Chjave")
SHEETS = os.path.join(HERE, "sheets")

# ---------------------------------------------------------------- le signe
N = 8          # côté du signe, en unités
STROKE = 2     # épaisseur du C
HEART = 2      # côté du carré
DOOR = 2       # hauteur de la porte
CLEAR = 2      # zone de protection autour du signe


def mark_rects():
    """Le signe en rectangles (x, y, largeur, hauteur, rôle), en unités, origine en haut à gauche."""
    side = (N - 2 * STROKE - DOOR) / 2          # ce qui reste du côté droit, au-dessus et au-dessous de la porte
    c = [(0, 0, N, STROKE), (0, N - STROKE, N, STROKE), (0, STROKE, STROKE, N - 2 * STROKE),
         (N - STROKE, STROKE, STROKE, side), (N - STROKE, N - STROKE - side, STROKE, side)]
    h0 = (N - HEART) / 2
    return [(*r, "c") for r in c] + [(h0, h0, HEART, HEART, "heart")]


def c_outline(u, ox=0.0, oy=0.0):
    """Le C d'un seul tenant : ses douze sommets, dans le sens des aiguilles d'une montre."""
    s, side = STROKE, (N - 2 * STROKE - DOOR) / 2
    pts = [(0, 0), (N, 0), (N, s + side), (N - s, s + side), (N - s, s), (s, s), (s, N - s), (N - s, N - s),
           (N - s, N - s - side), (N, N - s - side), (N, N), (0, N)]
    return [(ox + x * u, oy + y * u) for x, y in pts]


def mark_svg(size, c, heart, bg=None, pad=0, title="Chjave"):
    """Le signe en SVG : deux formes, le C et le carré. `pad` est une marge, en unités."""
    u = size / (N + 2 * pad)
    o = pad * u
    pts = " ".join(f"{x:g},{y:g}" for x, y in c_outline(u, o, o))
    h0 = o + (N - HEART) / 2 * u
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{size:g}" height="{size:g}" viewBox="0 0 {size:g} {size:g}" role="img" aria-label="{title}">']
    if bg:
        out.append(f'  <rect width="{size:g}" height="{size:g}" fill="{bg}"/>')
    out.append(f'  <polygon points="{pts}" fill="{c}"/>')
    out.append(f'  <rect x="{h0:g}" y="{h0:g}" width="{HEART * u:g}" height="{HEART * u:g}" fill="{heart}"/>')
    return "\n".join(out + ["</svg>", ""])


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


def export_marks():
    write(os.path.join(HERE, "chjave-mark.svg"), mark_svg(256, NUIT, MYRTE))
    write(os.path.join(HERE, "chjave-mark-on-dark.svg"), mark_svg(256, LAIT, LAVANDE))
    write(os.path.join(HERE, "chjave-mark-mono.svg"), mark_svg(256, "currentColor", "currentColor"))


# ---------------------------------------------------------------- l'icône de l'app
ICON_SCALE = 0.5   # le signe occupe la moitié de l'icône : u = 64 px sur 1024


def srgb(hexa):
    return "srgb:" + ",".join(f"{int(hexa[i:i + 2], 16) / 255:.5f}" for i in (1, 3, 5)) + ",1.00000"


def export_app_icon():
    """Une icône Icon Composer : un fond Myrte, un calque avec le signe. macOS dessine lui-même la forme
    arrondie, le reflet du bord et les versions sombre et teintée ; nous ne fournissons que l'aplat."""
    size = 1024
    u = size * ICON_SCALE / N
    o = (size - N * u) / 2
    pts = " ".join(f"{x:g},{y:g}" for x, y in c_outline(u, o, o))
    h0 = o + (N - HEART) / 2 * u
    layer = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}">\n'
             f'  <polygon points="{pts}" fill="{LAIT}"/>\n'
             f'  <rect x="{h0:g}" y="{h0:g}" width="{HEART * u:g}" height="{HEART * u:g}" fill="{LAVANDE}"/>\n</svg>\n')
    icon = os.path.join(APP, "AppIcon.icon")
    write(os.path.join(icon, "Assets", "mark.svg"), layer)
    write(os.path.join(icon, "icon.json"), json.dumps({
        "fill": {"linear-gradient": [srgb(MYRTE), srgb(MYRTE)]},
        "groups": [{
            "layers": [{"glass": False, "image-name": "mark.svg", "name": "mark"}],
            "shadow": {"kind": "none", "opacity": 0},
            "specular": False,
            "translucency": {"enabled": False, "value": 0.5},
        }],
        "supported-platforms": {"squares": ["macOS"]},
    }, indent=2) + "\n")


# ---------------------------------------------------------------- le fichier maître (VectorCraft)
U = 24.0                       # l'unité sur les plans de travail, en points
W, H, GAP = 640.0, 480.0, 40.0
MAGENTA, GRID, SOFT = "#FF00FF", "#9AD8F5", "#5A5E66"
BOARDS = ["01 Signe", "02 Construction", "03 Zone de protection et tailles", "04 Versions de couleur",
          "05 Signe et nom", "06 Icône de l'app"]
steps = []


def cmd(command, **params):
    steps.append({"command": command, "params": params})
    return len(steps) - 1


def ref(i, path="id"):
    return f"${i}.{path}"


def solid(color):
    cmd("paint.setFill", color=color)
    cmd("paint.setStroke", none=True)


def hairline(color=MAGENTA, weight=0.25, dash=None):
    cmd("paint.setFill", none=True)
    cmd("paint.setStroke", color=color)
    cmd("stroke.set", weight=weight, dash=dash)


def box(x, y, w, h, color):
    cmd("shape.rectangle", x=x, y=y, width=w, height=h)
    solid(color)


def text(x, y, s, size=9.0, color=NUIT, font=None, style=None):
    t = cmd("text.create", x=x, y=y, text=s, size=size, color=color)
    if font:
        cmd("text.setStyle", id=ref(t), font=font, style=style)
    return t


def ab(i):
    return i * (W + GAP)


def mark(x, y, u, c, heart):
    """Le signe, coin haut gauche en (x, y) : le C en un seul tracé, puis le carré."""
    cmd("path.create", closed=True, anchors=[{"x": px, "y": py} for px, py in c_outline(u, x, y)])
    solid(c)
    h0 = (N - HEART) / 2 * u
    box(x + h0, y + h0, HEART * u, HEART * u, heart)


def build_master():
    cmd("file.new", name="chjave_master", width=W, height=H, units="Points", artboards=len(BOARDS),
        artboardLayout={"layout": "row", "spacing": GAP})
    cmd("artboard.setProps", artboards=[{"index": i, "name": n} for i, n in enumerate(BOARDS)])
    cmd("layer.setProps", name="Artwork")
    unused = cmd("swatch.unused")
    cmd("swatch.delete", names=ref(unused, "names"))
    for name, hexa in [("Nuit", NUIT), ("Lait", LAIT), ("Myrte", MYRTE), ("Lavande", LAVANDE)]:
        cmd("swatch.new", name=name, color=hexa, **{"global": True})
    cmd("swatch.newGroup", name="Chjave", swatches=["Nuit", "Lait", "Myrte", "Lavande"])

    side = N * U
    # 01 Signe : clair à gauche, sombre à droite
    box(ab(0), 0, W / 2, H, LAIT)
    box(ab(0) + W / 2, 0, W / 2, H, NUIT)
    mark(ab(0) + (W / 2 - side) / 2, (H - side) / 2, U, NUIT, MYRTE)
    mark(ab(0) + W / 2 + (W / 2 - side) / 2, (H - side) / 2, U, LAIT, LAVANDE)

    # 02 Construction
    cx0, cy0 = ab(1) + (W - side) / 2, (H - side) / 2 - 16
    box(ab(1), 0, W, H, LAIT)
    mark(cx0, cy0, U, "#D9D3F5", LAVANDE)

    # 03 Zone de protection et tailles minimales
    box(ab(2), 0, W, H, LAIT)
    px0, py0 = ab(2) + 80, (H - side) / 2 - 30
    mark(px0, py0, U, NUIT, MYRTE)
    sizes = [64, 32, 24, 16]
    sx = px0 + side + 4 * U
    for s in sizes:
        mark(sx, py0 + side - s, s / N, NUIT, MYRTE)
        sx += s + 28

    # 04 Versions de couleur
    cells = [(LAIT, NUIT, MYRTE, "Sur Lait"), (NUIT, LAIT, LAVANDE, "Sur Nuit"), (MYRTE, LAIT, LAVANDE, "Sur Myrte"),
             (LAVANDE, NUIT, MYRTE, "Sur Lavande"), ("#FFFFFF", "#000000", "#000000", "Une couleur, noir"),
             ("#000000", "#FFFFFF", "#FFFFFF", "Une couleur, blanc")]
    cw, ch = W / 3, H / 2
    for i, (bg, c, heart, _) in enumerate(cells):
        x, y = ab(3) + (i % 3) * cw, (i // 3) * ch
        box(x, y, cw, ch, bg)
        mu = 12.0
        mark(x + (cw - N * mu) / 2, y + (ch - N * mu) / 2 - 8, mu, c, heart)

    # 05 Signe et nom : la hauteur des capitales est celle de la contre-forme (4u), l'écart vaut le trait (2u)
    box(ab(4), 0, W, H / 2, LAIT)
    box(ab(4), H / 2, W, H / 2, NUIT)
    lu = 12.0
    cap = 4 * lu
    size = cap / 0.727            # hauteur des capitales d'Inter : 0,727 em
    for row, (c, heart) in enumerate([(NUIT, MYRTE), (LAIT, LAVANDE)]):
        y = row * H / 2 + (H / 2 - N * lu) / 2
        x = ab(4) + 150
        mark(x, y, lu, c, heart)
        text(x + N * lu + 2 * lu, y + 6 * lu, "Chjave", size=size, color=c, font="Inter", style="SemiBold")

    # 06 Icône de l'app : le fond Myrte, le signe à la moitié de la largeur. La forme arrondie est celle de macOS.
    box(ab(5), 0, W, H, "#C9CED6")
    isz = 320.0
    ix, iy = ab(5) + 60, (H - isz) / 2
    cmd("shape.rectangle", x=ix, y=iy, width=isz, height=isz, radius=isz * 0.225)
    solid(MYRTE)
    iu = isz * ICON_SCALE / N
    mark(ix + (isz - N * iu) / 2, iy + (isz - N * iu) / 2, iu, LAIT, LAVANDE)
    tx = ix + isz + 60
    for s in (64, 32, 16):
        cmd("shape.rectangle", x=tx, y=iy + isz - s, width=s, height=s, radius=s * 0.225)
        solid(MYRTE)
        su = s * ICON_SCALE / N
        mark(tx + (s - N * su) / 2, iy + isz - s + (s - N * su) / 2, su, LAIT, LAVANDE)
        tx += s + 24

    # ---- Construction (verrouillée à la fin)
    construction = cmd("layer.new", name="Construction")
    for k in range(-2, N + 3):
        cmd("shape.line", x1=cx0 + k * U, y1=cy0 - 2 * U, x2=cx0 + k * U, y2=cy0 + (N + 2) * U)
        hairline(GRID)
        cmd("shape.line", x1=cx0 - 2 * U, y1=cy0 + k * U, x2=cx0 + (N + 2) * U, y2=cy0 + k * U)
        hairline(GRID)
    cmd("path.create", closed=True, anchors=[{"x": px, "y": py} for px, py in c_outline(U, cx0, cy0)])
    hairline(MAGENTA, 0.5)
    h0 = (N - HEART) / 2 * U
    cmd("shape.rectangle", x=cx0 + h0, y=cy0 + h0, width=HEART * U, height=HEART * U)
    hairline(MAGENTA, 0.5)
    cmd("shape.line", x1=cx0 - 2 * U, y1=cy0 + N * U / 2, x2=cx0 + (N + 2) * U, y2=cy0 + N * U / 2)
    hairline(MAGENTA, 0.25, [2, 2])
    cmd("shape.line", x1=cx0 + N * U / 2, y1=cy0 - 2 * U, x2=cx0 + N * U / 2, y2=cy0 + (N + 2) * U)
    hairline(MAGENTA, 0.25, [2, 2])
    # zone de protection : 2u de chaque côté
    cmd("shape.rectangle", x=px0 - CLEAR * U, y=py0 - CLEAR * U, width=(N + 2 * CLEAR) * U, height=(N + 2 * CLEAR) * U)
    hairline(MAGENTA, 0.5, [4, 3])
    cmd("layer.setProps", id=ref(construction), locked=True)

    # ---- Annotations
    cmd("layer.new", name="Annotations")
    text(ab(0) + 24, 34, "Chjave · le signe", 12)
    text(ab(0) + W / 2 + 24, 34, "sur fond sombre", 12, LAIT)
    text(ab(1) + 24, 34, f"Construction · grille de {N} unités · ici u = {U:g} pt", 12)
    for n, s in enumerate([
            f"C : carré de {N}u, trait {STROKE}u, contre-forme {N - 2 * STROKE}u",
            f"Porte : {DOOR}u de haut, au milieu du côté droit",
            f"Carré : {HEART}u, au centre. Il passe exactement par la porte.",
            "Tous les sommets sont sur la grille. À 16 px, u = 2 px : aucun bord flou.",
            "Aucune correction optique : le carré reste au centre géométrique, c'est lui qu'on centre dans une icône."]):
        text(ab(1) + 24, H - 86 + n * 14, s, 9)
    for k, lab in [(0, "0"), (STROKE, f"{STROKE}u"), (N / 2, f"{N // 2}u"), (N - STROKE, f"{N - STROKE}u"), (N, f"{N}u")]:
        text(cx0 + k * U - 5, cy0 - 2 * U - 6, lab, 8, MAGENTA)
        text(cx0 - 2 * U - 22, cy0 + k * U + 3, lab, 8, MAGENTA)
    text(ab(2) + 24, 34, f"Zone de protection : {CLEAR}u de chaque côté · taille minimale : 16 px", 12)
    text(px0 - CLEAR * U, py0 - CLEAR * U - 6, f"{CLEAR}u", 8, MAGENTA)
    sx = px0 + side + 4 * U
    for s in sizes:
        text(sx, py0 + side + 16, f"{s} px", 8, SOFT)
        sx += s + 28
    for i, (bg, c, _, lab) in enumerate(cells):
        text(ab(3) + (i % 3) * cw + 14, (i // 3) * ch + ch - 14, lab, 9, c)
    text(ab(4) + 24, 34, "Signe et nom · capitales = contre-forme (4u) · écart = trait (2u) · Inter SemiBold", 12)
    text(ab(5) + 24, 34, "Icône de l'app · fond Myrte, signe à la moitié de la largeur (u = 64 px sur 1024)", 12)
    text(ab(5) + 24, H - 30, "La forme arrondie, le reflet et les versions sombre et teintée sont dessinés par macOS (Icon Composer).", 9, SOFT)

    jsonl = os.path.join(HERE, "chjave_master.jsonl")
    write(jsonl, "\n".join(json.dumps(s) for s in steps) + "\n")
    native = os.path.join(HERE, "chjave_master.vectorcraft")
    r = subprocess.run(["vectorcraft-cli", "run", "--commands", jsonl, "--export", native,
                        "--export", os.path.join(HERE, "chjave_master.pdf")], capture_output=True, text=True)
    failed = [line for line in r.stdout.splitlines() if '"error"' in line]
    if r.returncode != 0 or failed:
        sys.exit("VectorCraft : " + (failed[0] if failed else r.stderr.strip())[:600])
    os.remove(jsonl)
    os.makedirs(SHEETS, exist_ok=True)
    for i, name in enumerate(["signe", "construction", "protection", "couleurs", "signe-et-nom", "icone"]):
        subprocess.run(["vectorcraft-cli", "convert", native, os.path.join(SHEETS, f"{i + 1:02d}-{name}.png"),
                        "--artboard", str(i), "--scale", "2"], check=True, stdout=subprocess.DEVNULL)
    return native


def export_lockups():
    """Le signe et le nom, texte vectorisé : le fichier s'affiche pareil partout, sans la police."""
    lu = 12.0
    size = 4 * lu / 0.727
    for name, c, heart in [("chjave-lockup.svg", NUIT, MYRTE), ("chjave-lockup-on-dark.svg", LAIT, LAVANDE)]:
        global steps
        steps = []
        w = N * lu + 2 * lu + 232
        cmd("file.new", name="lockup", width=w, height=N * lu, units="Points")
        mark(0, 0, lu, c, heart)
        text(N * lu + 2 * lu, 6 * lu, "Chjave", size=size, color=c, font="Inter", style="SemiBold")
        jsonl = os.path.join(HERE, "lockup.jsonl")
        write(jsonl, "\n".join(json.dumps(s) for s in steps) + "\n")
        native = os.path.join(HERE, "lockup.vectorcraft")
        subprocess.run(["vectorcraft-cli", "run", "--commands", jsonl, "--export", native], check=True, stdout=subprocess.DEVNULL)
        subprocess.run(["vectorcraft-cli", "convert", native, os.path.join(HERE, name), "--outline-text"],
                       check=True, stdout=subprocess.DEVNULL)
        os.remove(jsonl)
        os.remove(native)


if __name__ == "__main__":
    export_marks()
    export_app_icon()
    build_master()
    export_lockups()
    print("signe, icône et fichier maître ->", os.path.relpath(HERE, ROOT))
