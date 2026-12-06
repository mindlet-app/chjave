"""Kit de maquettage de Chjave : tokens, briques, composants, planches.

Tout écran est un arbre de boîtes en mise en page automatique (comme du flexbox) :
on n'écrit jamais de coordonnées, on empile. FigCraft calcule les tailles.

    from kit import *
    ecran = v([t("Bonjour"), hr(), h([key("↵"), lab("copier")], gap=6)], pad=20, w=320, fill=C.bg, stroke=C.ink)
    build(board("demo", "Démo", "", [section("Un écran", "", [screen("01 Bonjour", ecran, w=320)])]))

Règles de la DA (voir README.md) :
- angles droits partout où c'est nous qui dessinons ; filets de 1 px ; unité u = 8 px (4 pour le fin) ;
- deux polices : Inter (ce qu'on lit), JetBrains Mono en capitales espacées (ce que le système dit) ;
- une seule couleur vive, le violet, qui veut dire « tu es ici / voilà ce qui va partir » ;
- ce que macOS ou iOS dessine lui-même (Touch ID, clavier, AutoFill, feux de fenêtre) reste natif
  et porte l'étiquette SYSTÈME dans les annotations.
"""
import contextlib
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")
SANS, MONO = "Inter", "JetBrains Mono"
U = 8


# ================================================================ tokens
class Theme:
    def __init__(self, name, **kw):
        self.name = name
        self.__dict__.update(kw)


# Les neutres, Signal et Brique viennent de la charte Mindlet : Nuit, Lait, Carte, Grille, Brume.
# L'accent est propre à Chjave : un violet, même teinte (290°) dans ses deux tons.
# Le ton suit le fond qui le porte : profond sur un fond clair, pastel sur un fond sombre.
# Changer la couleur de l'app, c'est changer ces deux lignes, puis `python3 export_app_assets.py`
# (l'app) et `python3 build_all.py` (les maquettes). La ligne de commande a sa copie dans `style.rs`.
MYRTE = "#452B8A"    # violet profond  oklch(38 % 0,15 290)  texte Lait dessus 9,6:1
LAVANDE = "#B6AEEE"  # violet pastel   oklch(78 % 0,09 290)  texte Nuit dessus 9,6:1
NUIT, LAIT = "#0B0C0F", "#F5F3EC"
# Les accents qu'on peut choisir dans les réglages : la même clarté que Myrte et Lavande
# (38 % et 78 % en OKLCH), une autre teinte. La chroma baisse là où le sRGB ne la porte pas.
# Chaque accent garde au moins 8,6:1 avec Lait et 9,5:1 avec Nuit (brand-math matrix).
# Le premier est celui de Chjave ; l'app lit les autres dans Assets.xcassets/Accents.
ACCENTS = {
    "violet": (MYRTE, LAVANDE),         # oklch(38 % 0,15 290)  / oklch(78 % 0,09 290)
    "blue": ("#014182", "#90BAF1"),     # oklch(38 % 0,124 255) / oklch(78 % 0,09 255)
    "green": ("#005032", "#83CAA4"),    # oklch(38 % 0,086 160) / oklch(78 % 0,09 160)
    "graphite": ("#3F4349", "#B3B8BF"), # oklch(38 % 0,012 260) / oklch(78 % 0,012 260)
}
LIGHT = Theme(
    "clair",
    bg="#F5F3EC",        # Lait   : le papier
    surface="#ECE8DE",   # Carte  : pieds, en-têtes, champs au repos
    line="#DAD5C8",      # Grille : filets fins
    ink="#0B0C0F",       # Nuit   : texte, filets forts, bouton plein        17,6:1 sur bg
    text2="#5A5E66",     # texte secondaire                                   5,9:1 sur bg
    text3="#8E949E",     # Brume  : décor, désactivé (jamais une info seule)  2,8:1
    accent=MYRTE,        # Myrte  : sélection, action imminente               9,6:1 sur bg
    on_accent=LAIT,      # texte sur l'accent                                 9,6:1
    accent_inv=LAVANDE,  # l'accent posé sur un fond inversé (bandeau, signe) 9,6:1 sur inv
    danger="#B8442C",    # Brique : erreur, suppression                       5,0:1 sur bg
    warn="#FF6A3D",      # Signal : avertissement (en aplat, texte Nuit)
    inv="#0B0C0F", on_inv="#F5F3EC", on_inv2="#B9BCC2",
    scrim=NUIT,          # le voile entre une feuille et la fenêtre dessous
    island="#000000",    # l'îlot : le noir de l'encoche, pour s'y fondre
)
DARK = Theme(
    "sombre",
    bg="#0B0C0F", surface="#16181D", line="#2A2D35", ink="#F5F3EC", text2="#A3A8B1", text3="#6B7079",
    accent=LAVANDE, on_accent=NUIT, accent_inv=MYRTE, danger="#FF8A6B", warn="#FF6A3D",
    inv="#F5F3EC", on_inv="#0B0C0F", on_inv2="#5A5E66", scrim=NUIT, island="#000000",
)
BOARD_BG = "#E6E2D6"      # le fond des planches, un cran sous Carte
SYS = "#8E949E"           # couleur des annotations « système »


class _Current:
    """C.ink, C.bg… : les couleurs du thème courant (voir `theme()`)."""
    th = LIGHT

    def __getattr__(self, k):
        return getattr(_Current.th, k)


C = _Current()


@contextlib.contextmanager
def theme(th):
    old, _Current.th = _Current.th, th
    try:
        yield th
    finally:
        _Current.th = old


# ================================================================ briques
def flat(kids):
    out = []
    for k in kids or []:
        if k is None or k is False:
            continue
        if isinstance(k, (list, tuple)):
            out += flat(k)
        else:
            out.append(k)
    return out


def t(s, size=14, weight=400, color=None, fam=SANS, grow=False, w=None, lh=None, ls=None, upper=False,
      align=None, under=False, strike=False, maxlines=None, tnum=False):
    """Un texte. grow=True : prend la largeur restante et passe à la ligne. w=N : largeur fixe."""
    p = {"fontFamily": fam, "fontSize": size, "fontWeight": weight, "fill": color or C.ink,
         "lineHeight": lh or round(size * 1.45)}
    if ls is not None:
        p["letterSpacing"] = ls
    if upper:
        p["textCase"] = "upper"
    if align:
        p["textAlign"] = align
    if under:
        p["textDecoration"] = "underline"
    if strike:
        p["textDecoration"] = "strikethrough"
    if maxlines:
        p["maxLines"] = maxlines
    if tnum:
        p["features"] = {"tnum": True}
    d = {"type": "text", "text": str(s), "props": p}
    if grow:
        p["sizingH"] = "fill"
        p["textAutoResize"] = "height"
    elif w:
        d["width"] = w
        p["textAutoResize"] = "height"
    return d


def lab(s, color=None, size=10.5, grow=False, w=None, align=None, weight=500):
    """Étiquette : mono, capitales, espacée. La voix « système » de l'interface."""
    return t(s, size=size, weight=weight, fam=MONO, color=color or C.text2, ls="8%", upper=True, lh=16,
             grow=grow, w=w, align=align)


def mono(s, size=13, color=None, weight=400, grow=False, w=None, lh=None, align=None):
    return t(s, size=size, weight=weight, fam=MONO, color=color or C.ink, grow=grow, w=w, lh=lh or round(size * 1.5),
             align=align)


def box(kids, d="h", gap=0, pad=0, w=None, h=None, fill=None, stroke=None, align=None, justify=None, name=None,
        clip=False, radius=0, sw=1, wrap=False, effects=None, opacity=None, dash=None, sides=None):
    """La boîte de base. d : "h" ou "v". w/h : None = épouse le contenu, "fill" = remplit, N = fixe.
    align : axe transverse (min|center|max). justify : axe principal (min|center|max|spaceBetween).
    sides=(haut, droite, bas, gauche) : épaisseur du filet par côté, ex. sides=(0, 0, 1, 0) pour un filet dessous."""
    p = {"layout": "horizontal" if d == "h" else "vertical", "gap": gap,
         "padding": pad if isinstance(pad, (int, float)) else list(pad), "fill": fill or "none",
         "cornerRadius": radius}
    if stroke:
        p.update(stroke=stroke, strokeWeight=sw, strokeAlign="inside")
        if dash:
            p["dashes"] = dash
        if sides:
            p.update(strokeTopWeight=sides[0], strokeRightWeight=sides[1], strokeBottomWeight=sides[2],
                     strokeLeftWeight=sides[3])
    else:
        p["stroke"] = "none"
    if align:
        p["crossAlign"] = align
    if justify:
        p["mainAlign"] = justify
    if clip:
        p["clip"] = True
    if wrap:
        p["wrap"] = True
    if effects:
        p["effects"] = effects
    if opacity is not None:
        p["opacity"] = opacity
    n = {"type": "frame", "props": p, "children": flat(kids)}
    for axis, val, key in (("H", w, "width"), ("V", h, "height")):
        if val in ("fill", "hug"):
            p["sizing" + axis] = val
        elif val is None:
            p["sizing" + axis] = "hug"
        else:
            p["sizing" + axis] = "fixed"
            n[key] = val
    if name:
        n["name"] = name
    return n


def h(kids, **kw):
    return box(kids, d="h", **kw)


def v(kids, **kw):
    return box(kids, d="v", **kw)


def hr(color=None, weight=1):
    """Filet horizontal, sur toute la largeur d'une pile verticale."""
    return {"type": "rectangle", "height": weight, "width": 10,
            "props": {"fill": color or C.line, "stroke": "none", "sizingH": "fill", "cornerRadius": 0}}


def vr(color=None, weight=1, h_=None):
    """Filet vertical. h_=N : hauteur fixe (sûr partout). Sans h_ : remplit la hauteur, à n'utiliser que dans
    une rangée de hauteur FIXE. Entre deux cellules, préférer box(..., sides=(0, 0, 0, 1))."""
    p = {"fill": color or C.line, "stroke": "none", "cornerRadius": 0}
    if h_ is None:
        p["sizingV"] = "fill"
    return {"type": "rectangle", "width": weight, "height": h_ or 10, "props": p}


def grow():
    """Ressort horizontal : pousse ce qui suit au bout de la rangée."""
    return {"type": "frame", "width": 1, "height": 1, "props": {"fill": "none", "stroke": "none", "sizingH": "fill"}}


def vgrow():
    """Ressort vertical : à n'utiliser que dans une pile de hauteur FIXE (sinon la hauteur devient fausse)."""
    return {"type": "frame", "width": 1, "height": 1, "props": {"fill": "none", "stroke": "none", "sizingV": "fill"}}


def gap(n):
    return {"type": "frame", "width": n, "height": n, "props": {"fill": "none", "stroke": "none"}}


def rect(w, h_, fill=None, stroke=None, radius=0, grow_h=False):
    p = {"fill": fill or "none", "stroke": stroke or "none", "cornerRadius": radius}
    if stroke:
        p.update(strokeWeight=1, strokeAlign="inside")
    if grow_h:
        p["sizingH"] = "fill"
    return {"type": "rectangle", "width": w, "height": h_, "props": p}


def shadow(y=16, blur=40, alpha="33"):
    """L'ombre d'une fenêtre flottante : c'est macOS qui la pose, on la montre pour le contexte."""
    return [{"type": "dropShadow", "color": "#0B0C0F" + alpha, "offset": [0, y], "radius": blur}]


# ================================================================ icônes
# Grille de 16, trait de 1,5, extrémités carrées. Géométrie simple : cercles, droites, angles.
ICONS = {
    "search": "M7 2.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0 -9M10.5 10.5L14 14",
    "key": "M5 5.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0 -5M7.5 8H14M11.5 8v2.5M14 8v2",
    "lock": "M3.5 7.5h9v6h-9zM5.5 7.5V5a2.5 2.5 0 0 1 5 0v2.5",
    "unlock": "M3.5 7.5h9v6h-9zM5.5 7.5V5a2.5 2.5 0 0 1 4.8 -1",
    "folder": "M2 4h4.5l1.5 1.5H14v7.5H2z",
    "copy": "M5.5 5.5h8v8h-8zM2.5 10.5v-8h8",
    "plus": "M8 3v10M3 8h10",
    "check": "M3 8.5l3.5 3.5L13 4.5",
    "x": "M3.5 3.5l9 9M12.5 3.5l-9 9",
    "right": "M6 3.5l4.5 4.5L6 12.5",
    "left": "M10 3.5L5.5 8L10 12.5",
    "down": "M3.5 6l4.5 4.5L12.5 6",
    "up": "M3.5 10L8 5.5L12.5 10",
    "sync": "M13 6.5A5.2 5.2 0 0 0 3.5 5.5M3 3v3h3M3 9.5a5.2 5.2 0 0 0 9.5 1M13 13v-3h-3",
    "clock": "M8 2.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0 -11M8 5v3.5l2.5 1.5",
    "eye": "M1.5 8L4.5 4.5h7L14.5 8L11.5 11.5h-7zM8 6a2 2 0 1 0 0 4a2 2 0 1 0 0 -4",
    "eyeoff": "M1.5 8L4.5 4.5h7L14.5 8L11.5 11.5h-7zM2.5 2.5l11 11",
    "shield": "M8 2l5 2v4.5L8 14L3 8.5V4z",
    "sliders": "M2.5 5h7M12.5 5h1M2.5 11h1M6.5 11h7M9.5 3.5h3v3h-3zM3.5 9.5h3v3h-3z",
    "trash": "M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.5 9h6l.5 -9",
    "pencil": "M3 13l.5 -3L11 2.5l2.5 2.5L6 12.5zM9.5 4l2.5 2.5",
    "globe": "M8 2.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0 -11M2.5 8h11M8 2.5L5.5 8L8 13.5M8 2.5L10.5 8L8 13.5",
    "user": "M8 3a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0 -5M3 13.5v-1.5l2 -2h6l2 2v1.5",
    "qr": "M2.5 2.5h4v4h-4zM9.5 2.5h4v4h-4zM2.5 9.5h4v4h-4zM9.5 9.5h1.5v1.5M13.5 9.5v4h-2M9.5 13.5h.5",
    "warn": "M8 2.5L14 13H2zM8 6.5v3M8 11v.5",
    "info": "M8 2.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0 -11M8 7.5v3.5M8 5v.5",
    "star": "M8 2.5l1.7 3.6l3.8 .5l-2.8 2.7l.7 3.9L8 11.3l-3.4 1.9l.7 -3.9L2.5 6.6l3.8 -.5z",
    "branch": "M4.5 5.5v5M4.5 2.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0 -3M4.5 10.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0 -3"
              "M11.5 3.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0 -3M11.5 6.5v1.5l-3 2h-4",
    "terminal": "M2 3h12v10H2zM4.5 6l2 2l-2 2M8 10.5h3",
    "import": "M8 2.5v8M4.5 7.5L8 11l3.5 -3.5M2.5 13.5h11",
    "export": "M8 11V3M4.5 6L8 2.5L11.5 6M2.5 13.5h11",
    "faceid": "M2.5 5.5v-3h3M10.5 2.5h3v3M13.5 10.5v3h-3M5.5 13.5h-3v-3M6 6v1.5M10 6v1.5M8 6v3h-.8M6 10.8l2 .7l2 -.7",
    "touchid": "M4 12.5V8a4 4 0 0 1 8 0v4.5M6 13.5V8a2 2 0 0 1 4 0v5.5M8 8v5.5",
    "return": "M13 3.5v5H4M6.5 6L4 8.5L6.5 11",
    "history": "M3 3v3h3M3.3 6A5.5 5.5 0 1 1 2.5 8.5M8 5v3.5l2.5 1.5",
    "tag": "M2.5 2.5h5.5l5.5 5.5l-5.5 5.5l-5.5 -5.5zM5.5 5.5h.5",
    "menu": "M2.5 4.5h11M2.5 8h11M2.5 11.5h11",
    "ext": "M9.5 2.5h4v4M13.5 2.5L8 8M11.5 9.5v4h-9v-9h4",
    "bolt": "M9 2L4 9h4l-1 5l5 -7H8z",
    "wifioff": "M2 6l6 7l6 -7M2 6h12M3 2.5l10 11",
    "scan": "M2.5 5.5v-3h3M10.5 2.5h3v3M13.5 10.5v3h-3M5.5 13.5h-3v-3M2.5 8h11",
}
_NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+)")


def _scale_path(d, s):
    """Met un tracé à l'échelle (les drapeaux des arcs ne sont pas des longueurs)."""
    if s == 1:
        return d
    out = []
    for cmd, args in re.findall(r"([MLHVCSQTAZmlhvcsqtaz])([^MLHVCSQTAZmlhvcsqtaz]*)", d):
        nums = [float(n) for n in _NUM.findall(args)]
        if cmd in "aA":
            for i in range(0, len(nums), 7):
                a = nums[i:i + 7]
                nums[i:i + 7] = [a[0] * s, a[1] * s, a[2], a[3], a[4], a[5] * s, a[6] * s]
        else:
            nums = [n * s for n in nums]
        out.append(cmd + " ".join(f"{n:.3f}".rstrip("0").rstrip(".") for n in nums))
    return "".join(out)


def icon(name, size=16, color=None, weight=1.5):
    """Une icône dans son carré. Tailles usuelles : 16 (texte), 20 (iOS), 24 (grand)."""
    s = size / 16
    vec = {"type": "vector", "path": _scale_path(ICONS[name], s), "x": 0, "y": 0,
           "props": {"fill": "none", "stroke": color or C.ink, "strokeWeight": weight * (1 if s <= 1.25 else 1.25),
                     "strokeCap": "square", "strokeJoin": "miter"}}
    return {"type": "frame", "width": size, "height": size, "name": f"icon/{name}",
            "props": {"fill": "none", "stroke": "none"}, "children": [vec]}


def mark(size=12, c=None, heart=None):
    """Le signe de Chjave : un C carré qui garde un carré violet, et une porte pour le laisser sortir.
    Grille de 8 unités : trait 2u, carré 2u, porte 2u. La construction est dans brand/build_brand.py."""
    u = size / 8
    c, heart = c or C.ink, heart or C.accent
    parts = [(rect(8 * u, 2 * u, fill=c), 0, 0), (rect(8 * u, 2 * u, fill=c), 0, 6 * u), (rect(2 * u, 4 * u, fill=c), 0, 2 * u),
             (rect(2 * u, u, fill=c), 6 * u, 2 * u), (rect(2 * u, u, fill=c), 6 * u, 5 * u), (rect(2 * u, 2 * u, fill=heart), 3 * u, 3 * u)]
    node = stack(size, size, parts)
    node["name"] = "signe"
    return node


def app_icon(size=22):
    """L'icône de l'app : le signe clair sur fond Myrte, dans les deux thèmes. Le signe occupe la moitié du carré."""
    return h([mark(size / 2, c=LAIT, heart=LAVANDE)], w=size, h=size, radius=round(size * 0.225), fill=MYRTE,
             align="center", justify="center", clip=True)


# ================================================================ composants
def key(s, inverse=False, color=None):
    """Une touche de clavier. Chaque action visible porte la sienne."""
    col = color or (C.on_inv if inverse else C.ink)
    return h([t(s, size=10, weight=500, fam=MONO, color=col, lh=14)], pad=[1, 5, 1, 5], stroke=col, align="center",
             justify="center", name="key")


def keys(pairs, inverse=False, gap_=16):
    """Suite « touche · action » des pieds de fenêtre."""
    col = C.on_inv2 if inverse else C.text2
    return h([h([key(k, inverse), lab(a, color=col)], gap=6, align="center") for k, a in pairs], gap=gap_, align="center")


def tag(s, solid=False, color=None, fill=None):
    """Pastille : 2FA, PROTO, SYSTÈME, un compteur…"""
    if solid:
        return h([t(s, size=10, weight=500, fam=MONO, color=color or C.on_inv, lh=14, upper=True, ls="6%")],
                 pad=[2, 6, 2, 6], fill=fill or C.inv, name="tag")
    col = color or C.text2
    return h([t(s, size=10, weight=500, fam=MONO, color=col, lh=14, upper=True, ls="6%")], pad=[2, 6, 2, 6],
             stroke=col if color else C.line, name="tag")


def btn(label, kind="primary", k=None, ico=None, w=None, size="m"):
    """Bouton. primary : plein encre. secondary : bordé. ghost : texte. danger : bordé brique. accent : violet."""
    fills = {"primary": (C.inv, C.on_inv, None), "secondary": (None, C.ink, C.ink), "ghost": (None, C.ink, None),
             "danger": (None, C.danger, C.danger), "accent": (C.accent, C.on_accent, None),
             "disabled": (C.surface, C.text3, None)}
    fill, fg, bd = fills[kind]
    pad = {"s": [5, 10, 5, 10], "m": [8, 14, 8, 14], "l": [13, 18, 13, 18]}[size]
    fs = {"s": 12, "m": 13, "l": 15}[size]
    kids = [ico and icon(ico, color=fg), t(label, size=fs, weight=500, color=fg, lh=round(fs * 1.4)),
            k and key(k, color=fg)]
    return h(kids, pad=pad, gap=8, fill=fill, stroke=bd, align="center", justify="center", w=w, name=f"btn/{kind}")


def field(label, value="", placeholder="", w="fill", focus=False, mono_=False, trailing=None, help_=None, error=None,
          secret=False):
    """Champ de saisie : étiquette au-dessus, boîte bordée. focus : bord encre de 2 px + curseur."""
    val = t("•" * 16 if secret and value else (value or placeholder), size=14, fam=MONO if mono_ else SANS,
            color=C.ink if value else C.text3, lh=20, grow=not focus)
    inner = h([val, focus and rect(2, 18, fill=C.ink), focus and grow(), trailing], pad=[9, 12, 9, 12],
              gap=2 if focus else 8, w="fill",
              fill=C.bg if focus else C.surface, stroke=C.danger if error else (C.ink if focus else C.line),
              sw=2 if focus else 1, align="center")
    return v([lab(label), inner, error and t(error, size=12, color=C.danger, grow=True),
              help_ and t(help_, size=12, color=C.text2, grow=True)], gap=6, w=w, name="field")


def toggle(on=False):
    """Interrupteur carré."""
    knob = rect(14, 14, fill=C.on_accent if on else C.text2)
    return h([knob], w=34, h=18, pad=[2, 2, 2, 2], fill=C.accent if on else C.surface, stroke=C.ink if on else C.line,
             justify="max" if on else "min", align="center", name="toggle")


def check(on=False, label=None):
    b = h([on and icon("check", size=12, color=C.on_inv, weight=2)], w=16, h=16, fill=C.inv if on else None,
          stroke=C.ink, align="center", justify="center")
    return h([b, label and t(label, size=13, lh=18)], gap=8, align="center") if label else b


def segmented(options, selected=0, w=None):
    """Choix exclusif : des cases jointives, la choisie en plein."""
    cells = []
    for i, o in enumerate(options):
        on = i == selected
        cells.append(h([t(o, size=12, weight=500, color=C.on_inv if on else C.ink, lh=16)], pad=[6, 12, 6, 12],
                       fill=C.inv if on else None, w="fill" if w else None, justify="center",
                       stroke=C.ink if i else None, sides=(0, 0, 0, 1)))
    return h(cells, stroke=C.ink, w=w, name="segmented")


def meter(value, total=4, w=None, label=None):
    """Jauge à segments (force d'un mot de passe, étapes)."""
    segs = [rect(28, 4, fill=C.ink if i < value else C.line, grow_h=bool(w)) for i in range(total)]
    return h([h(segs, gap=3, w=w or None), label and lab(label)], gap=10, align="center")


def progress(frac, w="fill", color=None, track=None, height=4):
    """Barre de progression ou de compte à rebours. frac entre 0 et 1."""
    total = w if isinstance(w, (int, float)) else 1000
    bar = h([rect(max(1, round(total * frac)), height, fill=color or C.ink)], w=w, h=height, fill=track or C.line, clip=True)
    return bar


def banner(text, kind="info", action=None, w="fill"):
    """Bandeau d'état dans une vue : info, warn, danger, ok."""
    col = {"info": C.ink, "warn": C.warn, "danger": C.danger, "ok": C.accent}[kind]
    ic = {"info": "info", "warn": "warn", "danger": "warn", "ok": "check"}[kind]
    return h([icon(ic), t(text, size=13, lh=18, grow=True), action], gap=10, pad=[10, 12, 10, 16], w=w, align="center",
             fill=C.surface, stroke=col, sides=(0, 0, 0, 4), name=f"banner/{kind}")


def avatar(initials, size=24, solid=False):
    return h([t(initials, size=round(size * 0.42), weight=600, fam=MONO, color=C.on_inv if solid else C.ink,
                lh=round(size * 0.5))], w=size, h=size, fill=C.inv if solid else None, stroke=C.ink, align="center",
             justify="center", name="avatar")


def stack(w, h_, items, fill=None, stroke=None, radius=0, clip=True):
    """Superposition libre (pour les mises en situation) : items = [(nœud, x, y), …]."""
    kids = []
    for node, x, y in items:
        node = dict(node)
        node["x"], node["y"] = x, y
        kids.append(node)
    p = {"fill": fill or "none", "stroke": stroke or "none", "clip": clip, "cornerRadius": radius}
    return {"type": "frame", "width": w, "height": h_, "props": p, "children": kids}


NOTCH_W = 185  # l'encoche d'un MacBook Pro 14 pouces, en points


def island(title=None, sub=None, secs=None, notch=NOTCH_W, bar=28):
    """L'îlot : ce que Chjave dit autour de l'encoche après une copie.
    Ouvert (avec un titre), il annonce ce qui est dans le presse-papiers. Réduit, il garde deux signes de part
    et d'autre de l'encoche : le carré de Chjave, et un contour carré qui se vide jusqu'à l'effacement.
    Noir dans les deux thèmes, le noir de l'encoche : les deux ne font qu'une forme. Sans encoche (notch=0),
    il pend au milieu de la barre de menus."""
    opened = title is not None
    w = max(notch + 2 * 64, 300) if opened else notch + 2 * 40
    r = 16 if opened else 9
    wing = (w - notch) // 2
    with theme(LIGHT):
        timer = secs is not None and [opened and t(str(secs), size=11, fam=MONO, color=C.on_inv2, lh=14),
                                      h([], w=10, h=10, stroke=LAVANDE, sw=2)]
        row = h([h([rect(8, 8, fill=LAVANDE)], w=wing, h=bar, pad=[0, 0, 0, 16], align="center"),
                 rect(notch or 1, 1),
                 h([grow(), timer], w=wing - (0 if notch else 1), h=bar, pad=[0, 15, 0, 0], gap=8, align="center")], h=bar)
        words = opened and v([lab(title, color=C.on_inv), t(sub, size=13, color=C.on_inv2, lh=18)], gap=3,
                             pad=[5, 16, 0, 16], h=52, w="fill")
        # Seuls les coins du bas sont ronds : le haut du corps dépasse du cadre, qui le coupe.
        body = v([rect(w, r), row, words], w=w, fill=C.island, radius=r, name="îlot")
    return stack(w, bar + (52 if opened else 0), [(body, 0, -r)])


def otp_code(code="482 913", size=34):
    return t(code, size=size, weight=500, fam=MONO, lh=round(size * 1.2), ls="2%", tnum=True)


# ================================================================ chrome système (dessiné par macOS)
def traffic():
    dots = [{"type": "ellipse", "width": 12, "height": 12, "props": {"fill": c, "stroke": "none"}}
            for c in ("#FF5F57", "#FEBC2E", "#28C840")]
    return h(dots, gap=8, align="center", name="feux")


def mac_window(title, content, w=960, h_=None, dark=False, toolbar=None, radius=12):
    """Une fenêtre macOS standard : coins arrondis, feux, barre de titre. Le contenu est à nous."""
    th = DARK if dark else LIGHT
    with theme(th):
        bar = h([traffic(), grow(), t(title, size=13, weight=600, color=C.text2, lh=18), grow(), gap(52)],
                pad=[0, 14, 0, 14], h=38, w="fill", align="center", fill=C.surface)
        return v([bar, toolbar, hr(C.line), content], w=w, h=h_, fill=C.bg, stroke="#0B0C0F40", radius=radius, clip=True,
                 effects=shadow(20, 50, "40"), name=f"fenêtre/{title}")


def mac_menubar(w=640, items=(), right=None, dark=False):
    """Le bout droit de la barre de menus macOS, avec notre icône."""
    with theme(DARK if dark else LIGHT):
        return h([t("", size=13), [t(i, size=13, weight=600 if n == 0 else 400, lh=18) for n, i in enumerate(items)],
                  grow(), right, t("ven. 4 déc.  14:02", size=13, lh=18)], gap=18, pad=[0, 14, 0, 14], h=28, w=w,
                 fill="#E9E5D9" if not dark else "#1B1D22", align="center", name="barre de menus")


# ================================================================ planches
def sys_note(s):
    return h([tag("système", color=SYS), t(s, size=12, color="#5A5E66", lh=17, grow=True)], gap=8, w="fill", align="min")


def screen(title, node, note=None, w=None, tags=(), sys=None):
    """Un écran légendé : « 01 Titre », pastilles (proto, ensuite, sombre…), l'écran, puis l'annotation UX."""
    with theme(LIGHT):
        head = h([lab(title, color=C.ink, size=11), [tag(x, solid=(x == "proto")) for x in tags]], gap=8, align="center")
        notes = v([note and t(note, size=12.5, color=C.text2, lh=18, grow=True), sys and sys_note(sys)], gap=6,
                  w=w or 360)
        return v([head, node, (note or sys) and notes], gap=14, name=title)


def section(title, intro, screens, gap_=56):
    with theme(LIGHT):
        row = h(screens, gap=gap_, wrap=True, w="fill", align="min")
        row["props"]["crossGap"] = 64  # quand les écrans passent à la ligne, les rangées ne se touchent plus
        return v([v([t(title, size=28, weight=500, lh=36, ls="-1%"), intro and t(intro, size=15, color=C.text2, lh=22, w=880)],
                    gap=8), hr(C.ink), row], gap=24, w="fill", name=title)


def board(name, title, intro, sections, w=3200):
    """Une planche : un titre, puis des sections d'écrans. Rendue en un PNG par section + un PNG d'ensemble."""
    with theme(LIGHT):
        head = v([h([mark(14), lab(f"chjave · {name} · 4 décembre 2026", color=C.ink, size=11)], gap=10, align="center"),
                  t(title, size=56, weight=500, lh=64, ls="-2%", w=1600),
                  intro and t(intro, size=18, color=C.text2, lh=28, w=1100)], gap=16)
        node = v([head] + list(sections), gap=96, pad=96, w=w, fill=BOARD_BG, name=name)
        node["x"], node["y"] = 0, 0
        return {"name": name, "node": node, "sections": sections, "w": w}


def _run(node, path_base, scale):
    script = path_base + ".script.json"
    doc = path_base + ".figcraft"
    with open(script, "w") as f:
        json.dump([{"command": "node.create", "params": node}], f, ensure_ascii=False)
    r = subprocess.run(["figcraft-cli", "run", script, "--out", doc], capture_output=True, text=True)
    bad = [line for line in r.stdout.splitlines() if '"ok":false' in line]
    if r.returncode or bad:
        print((r.stdout + r.stderr)[-1800:], file=sys.stderr)
        raise SystemExit(f"FigCraft a refusé {os.path.basename(script)}")
    os.remove(script)
    subprocess.run(["figcraft-cli", "render", doc, "--out", path_base + ".png", "--scale", str(scale)], check=True,
                   capture_output=True)
    return doc


def build(b, only=None, scale=2):
    """Écrit out/<nom>.png (ensemble, échelle 1) et out/<nom>/<n>-<section>.png (échelle 2), pour relire.
    Le fichier FigCraft, lui, est unique : build_all.py réunit toutes les planches dans design/chjave.figcraft.
    only : n'afficher que les sections dont le nom contient ce texte (pour itérer vite)."""
    name = b["name"]
    sec_dir = os.path.join(OUT, name)
    os.makedirs(sec_dir, exist_ok=True)
    made = []
    for i, s in enumerate(b["sections"], 1):
        if only and only.lower() not in s.get("name", "").lower():
            continue
        slug = re.sub(r"[^a-z0-9]+", "-", s.get("name", f"s{i}").lower()).strip("-")[:40]
        with theme(LIGHT):
            wrap = v([s], pad=64, w=b["w"], fill=BOARD_BG)
        wrap["x"], wrap["y"] = 0, 0
        base = os.path.join(sec_dir, f"{i:02d}-{slug}")
        doc = _run(wrap, base, scale)
        os.remove(doc)
        made.append(base + ".png")
    if not only:
        base = os.path.join(OUT, name)
        os.remove(_run(b["node"], base, 1))  # le fichier FigCraft unique est écrit par build_all.py
        made.append(base + ".png")
    for m in made:
        print(m)
    return made


# ================================================================ jeu de données commun (fictif)
# Les mêmes comptes sur toutes les planches, pour que les parcours se répondent d'un écran à l'autre.
# (dossier, nom, identifiant, adresse, 2FA ?, dernier usage)
ENTRIES = [
    ("mindlet", "github", "contact@exemple.fr", "github.com", True, "il y a 2 min"),
    ("mindlet", "ovh", "mindlet-admin", "ovh.com", True, "il y a 1 h"),
    ("mindlet", "stripe", "compta@exemple.fr", "dashboard.stripe.com", True, "hier"),
    ("mindlet", "apple-developer", "dev@exemple.fr", "developer.apple.com", True, "hier"),
    ("banque", "qonto", "mehdi", "app.qonto.com", False, "lundi"),
    ("perso", "impots", "1234567890123", "impots.gouv.fr", False, "12 nov."),
    ("clients", "wifi-bureau", "", "", False, "3 nov."),
    ("mindlet", "gitlab", "contact@exemple.fr", "gitlab.com", False, "28 oct."),
    ("perso", "github", "mehdi-perso", "github.com", True, "20 oct."),
    ("clients", "gitea-atelier", "admin", "git.atelier.exemple", False, "2 oct."),
]
TOTAL = 23                       # nombre d'entrées affiché dans les compteurs
FOLDERS = [("mindlet", 9, True), ("clients", 6, True), ("banque", 3, False), ("perso", 5, False)]   # (nom, entrées, partagé ?)
PEOPLE = [("MG", "Mehdi Ghoulam", "clé A828 3691 723D CDD4"), ("AM", "Anthony Menghi", "clé 51C0 77E2 9B4F 1A6D")]
EXAMPLE_OTP = "482 913"
EXAMPLE_PASSWORD = "kT7#vRq9-mZp2!xLw8@c"   # faux, pour les écrans où il est révélé
