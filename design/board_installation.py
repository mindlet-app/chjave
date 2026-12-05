"""Planche 06 : la fenêtre d'installation. Ce que montre l'image disque quand on l'ouvre.

Finder dessine la fenêtre, les deux icônes et leurs noms. Nous ne fournissons que l'image de fond
(640 × 400 points, et sa version Retina) et la position des icônes. Tout ce qui est écrit ici en
dehors des icônes et de leurs noms fait donc partie de l'image.

    python3 board_installation.py            la planche
    python3 board_installation.py --export   le fond retenu (piste A), pour scripts/release.sh
"""
import os
import sys

from kit import *
from kit import _run

W, H = 640, 400          # l'image de fond, en points
ICON = 128               # la taille des icônes, réglée dans la fenêtre du Finder
APP_X, APPS_X = 176, 464  # le centre des deux icônes
ICON_Y = 216             # leur centre vertical
FOLDER = "#5EB3F4"       # le dossier Applications, couleur du système : on ne le redessine pas


def app(size=ICON):
    """L'icône de l'app telle que macOS la pose : le carré occupe 100/128 de la case."""
    return h([app_icon(round(size * 100 / 128))], w=size, h=size, align="center", justify="center")


def applications(size=ICON):
    """Le dossier Applications, simplifié : c'est le Finder qui le dessine."""
    s = size / 128
    return stack(size, size, [
        (rect(46 * s, 14 * s, fill="#4FA3E6", radius=4 * s), 10 * s, 22 * s),
        (rect(108 * s, 82 * s, fill="#4FA3E6", radius=8 * s), 10 * s, 30 * s),
        (rect(108 * s, 74 * s, fill=FOLDER, radius=8 * s), 10 * s, 38 * s),
        (t("A", size=34 * s, weight=700, color="#3B8BD0", lh=round(40 * s)), 54 * s, 54 * s),
    ], clip=False)


def finder_label(s, dark_mode=False):
    """Le nom sous une icône : écrit par le Finder, noir en mode clair, blanc en mode sombre."""
    return t(s, size=13, color="#FFFFFF" if dark_mode else "#1D1D1F", lh=16)


def icons(dark_mode=False):
    """Les deux icônes et leurs noms, posées par le Finder sur notre fond."""
    top = ICON_Y - ICON // 2
    out = []
    for x, node, name in ((APP_X, app(), "Chjave"), (APPS_X, applications(), "Applications")):
        out.append((node, x - ICON // 2, top))
        label = finder_label(name, dark_mode)
        width = 7.6 * len(name)
        out.append((label, x - width / 2, top + ICON + 6))
    return out


def heading(ink, quiet):
    return v([lab("installation · macos", color=quiet, size=10.5),
              t("Glisse Chjave dans Applications.", size=22, weight=600, color=ink, lh=28, ls="-1%")], gap=8)


def footer(color):
    return h([lab("mindlet · logiciel libre, gnu gpl 3", color=color, size=9.5), grow(),
              lab("github.com/mindlet-app/chjave", color=color, size=9.5)], w=W - 80, align="center")


def squares(color, faded):
    """Le carré du signe qui sort par la porte, de l'app vers Applications : sept pas de 16."""
    out = []
    for i in range(7):
        x = APP_X + ICON // 2 + 16 + i * 16
        out.append((rect(8, 8, fill=color if i == 6 else faded[i]), x, ICON_Y - 4))
    return out


def fond_porte():
    """Le fond de la piste A, seul : ce qu'exporte `--export`."""
    with theme(LIGHT):
        fade = ["#D9D2EA", "#C5BBE0", "#AFA2D4", "#9887C6", "#7E6BB5", "#6450A3"]
        bg = [(rect(W, H, fill=C.bg), 0, 0), (mark(14), 40, 34), (heading(C.ink, C.text2), 40, 66)]
        bg += squares(C.accent, fade)
        bg += [(footer(C.text3), 40, H - 34)]
        return bg


def route_porte(dark_mode=False):
    """Piste A, retenue. Le papier Lait, le carré violet qui passe la porte."""
    return stack(W, H, fond_porte() + icons(dark_mode))


def route_nuit(dark_mode=True):
    """Piste B. Le fond Nuit, le carré Lavande."""
    with theme(DARK):
        fade = ["#2A2838", "#3D3958", "#544E7A", "#6E669C", "#8A82BF", "#A29AD9"]
        bg = [(rect(W, H, fill=C.bg), 0, 0), (mark(14, c=LAIT, heart=LAVANDE), 40, 34), (heading(C.ink, C.text2), 40, 66)]
        bg += squares(C.accent, fade)
        bg += [(footer(C.text3), 40, H - 34)]
        return stack(W, H, bg + icons(dark_mode))


def route_construction(dark_mode=False):
    """Piste C. La grille qui construit le signe, et une flèche droite."""
    with theme(LIGHT):
        grid = [(rect(1, H, fill=C.line), x, 0) for x in range(32, W, 32)] + \
               [(rect(W, 1, fill=C.line), 0, y) for y in range(32, H, 32)]
        arrow = [(rect(96, 2, fill=C.ink), APP_X + ICON // 2 + 16, ICON_Y - 1),
                 (rect(10, 10, fill=C.accent), APP_X + ICON // 2 + 112, ICON_Y - 5)]
        bg = [(rect(W, H, fill=C.bg), 0, 0)] + grid + [(mark(14), 40, 34),
                                                         (heading(C.ink, C.text2), 40, 66)]
        bg += arrow + [(footer(C.text2), 40, H - 34)]
        return stack(W, H, bg + icons(dark_mode))


def finder(content, dark=False):
    """La fenêtre du Finder qui montre l'image disque : barre de titre seule, sans barre d'outils ni
    barre latérale. Dessinée par macOS."""
    fill, title = ("#2B2C30", "#A3A8B1") if dark else ("#E4E4E7", "#77777D")
    bar = h([traffic(), grow(), t("Chjave 0.1.0", size=13, weight=600, color=title, lh=18), grow(), gap(52)],
            pad=[0, 12, 0, 12], h=28, w="fill", align="center", fill=fill)
    return v([bar, content], w=W, fill=fill, stroke="#0B0C0F40", radius=12, clip=True, effects=shadow(20, 50, "40"),
             name="finder/Chjave 0.1.0")


def make():
    with theme(LIGHT):
        pistes = section(
            "Trois pistes",
            "Même composition pour les trois : le titre en haut à gauche, l'app à gauche, Applications à droite, "
            "le chemin entre les deux. Seuls le fond et le chemin changent. Retenue : A.",
            [screen("A · La porte", finder(route_porte()),
                    "Le papier de l'app. Le carré violet du signe quitte l'app et passe la porte vers Applications, "
                    "comme il part de l'îlot après une copie. Le plus proche de Chjave.", w=W, tags=("proto",)),
             screen("B · Nuit", finder(route_nuit(), dark=True),
                    "Le thème sombre de l'app. Plus dense, plus « outil ».", w=W,
                    sys="En mode clair, le Finder écrit les noms des icônes en noir : sur ce fond, ils deviennent "
                        "illisibles. Cette piste ne marche que si on accepte ce défaut."),
             screen("C · Construction", finder(route_construction()),
                    "La grille qui construit le signe, posée sous les icônes. Une flèche droite, sans "
                    "fondu. Plus graphique, plus froide.", w=W)])
        modes = section(
            "La piste A dans les deux modes",
            "Le Finder suit le mode du Mac pour sa barre et pour les noms sous les icônes. Notre image, elle, ne change pas.",
            [screen("A · mode clair", finder(route_porte())),
             screen("A · mode sombre", finder(route_porte(dark_mode=True), dark=True),
                    sys="En mode sombre, les noms passent en blanc. Sur le Lait, ils se lisent mal : à vérifier sur "
                        "la vraie image disque avant de valider.", w=W)])
    return board("06-installation", "La fenêtre d'installation.",
                 "Ce qu'on voit en ouvrant Chjave-0.1.0.dmg : une seule chose à faire, glisser l'app dans Applications.",
                 [pistes, modes], w=2300)


DMG = os.path.join(HERE, "..", "scripts", "dmg")
PAPER_W, PAPER_H = 2560, 1600  # le papier exporté : plus grand que tout écran de Mac, en points


def export():
    """Écrit le fond de l'image disque pour scripts/release.sh : background.png et background@2x.png,
    que scripts/make-dmg.sh réunit en une image pour écrans Retina. La composition tient dans les
    640 × 400 du haut à gauche, la taille de la fenêtre à l'ouverture."""
    os.makedirs(DMG, exist_ok=True)
    # Le Finder n'étire jamais l'image : elle reste en haut à gauche et le reste de la fenêtre est
    # blanc. Le papier continue donc bien au-delà de 640 × 400, pour qui agrandit la fenêtre.
    with theme(LIGHT):
        paper = [(rect(PAPER_W, PAPER_H, fill=C.bg), 0, 0)]
    node = stack(PAPER_W, PAPER_H, paper + fond_porte())
    node["name"], node["x"], node["y"] = "dmg/background", 0, 0
    for scale, name in ((1, "background"), (2, "background@2x")):
        base = os.path.join(DMG, name)
        os.remove(_run(node, base, scale))
        print(os.path.normpath(base + ".png"))


if __name__ == "__main__":
    if sys.argv[1:] == ["--export"]:
        export()
    else:
        build(make(), only=sys.argv[1] if len(sys.argv) > 1 else None)
