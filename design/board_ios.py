"""Planche 04 : l'application iPhone de Chjave, et le remplissage automatique natif (Safari et apps).

Règle centrale : notre DA (angles droits, filets, mono en capitales, violet rare) pour tout ce que l'app dessine ;
l'aspect du système, simplifié en gris neutre et arrondi, pour ce qu'iOS dessine (barre d'état, clavier, barre de
suggestions, Face ID, feuilles et menus système). Les briques iPhone vivent ici, pas dans kit.py.

Faits vérifiés le 4 décembre 2026 (sources dans le compte rendu) :
- extension « AutoFill Credential Provider » (ASCredentialProviderViewController) : mots de passe (iOS 12),
  clés d'accès (iOS 17), codes à usage unique et insertion de texte (iOS 18), enregistrement et génération de
  mots de passe (iOS 26.2, clé SupportsSavePasswordCredentials) ;
- les propositions au-dessus du clavier viennent d'ASCredentialIdentityStore (aucun secret dedans) et sont
  dessinées par iOS ; la liste ouverte par la clé est notre vue, présentée par iOS ;
- chemin : Réglages > Général > Remplissage automatique et mots de passe (jusqu'à trois apps).
"""
import sys

from kit import *

# ================================================================ mesures iPhone (points)
PW, PH = 393, 852          # écran
SB = 54                    # barre d'état
SAFE = 34                  # zone de l'indicateur d'accueil
BEZEL = 9
FW = PW + 2 * BEZEL        # largeur hors tout d'un téléphone : les annotations s'y alignent
BODY = PH - SB - SAFE      # hauteur utile entre barre d'état et indicateur d'accueil (764)
GAP = 48                   # entre deux téléphones


# ================================================================ couleurs du système (gris neutres, pas notre charte)
SYS_L = Theme("sys-clair", bg="#F2F2F4", card="#FFFFFF", kb="#D6D8DD", key="#FFFFFF", key2="#B3B7C0", ink="#1C1C1E",
              text2="#6E6E73", text3="#A0A0A6", sep="#C9C9CE", web="#FFFFFF", field="#E6E6EA", filled="#FBF6CF",
              dim="#0B0C0F66")
SYS_D = Theme("sys-sombre", bg="#1C1C1E", card="#2C2C2E", kb="#242426", key="#6A6A6E", key2="#444447", ink="#FFFFFF",
              text2="#A1A1A6", text3="#6E6E73", sep="#48484A", web="#1C1C1E", field="#2C2C2E", filled="#4A4630",
              dim="#00000099")


def S():
    return SYS_D if C.th is DARK else SYS_L


# ================================================================ petites briques
def fr(s):
    """Espaces insécables du français : guillemets et ponctuation double ne passent jamais seuls à la ligne."""
    if not s or not isinstance(s, str):
        return s
    for a, b in (("« ", "«\u00a0"), (" »", "\u00a0»"), (" :", "\u00a0:"), (" ;", "\u00a0;"), (" ?", "\u00a0?"),
                 (" !", "\u00a0!"), ("n° ", "n°\u00a0")):
        s = s.replace(a, b)
    return s


_kit_t = t


def t(s, *a, **kw):   # noqa: F811  (le t() du kit, avec la typographie française)
    return _kit_t(fr(s), *a, **kw)


def L(s, color=None, **kw):
    """Étiquette mono, 11 pt au minimum sur iPhone."""
    return lab(s, color=color, size=11, **kw)


def st(s, size=17, weight=400, color=None, **kw):
    """Texte dessiné par le système (gris neutres)."""
    return t(s, size=size, weight=weight, color=color or S().ink, **kw)


def vec(path, w, h_, color, weight=1.5, cap="round", fill=None):
    """Un tracé libre dans sa boîte (pour les glyphes système, arrondis, que le kit n'a pas)."""
    v_ = {"type": "vector", "path": path, "x": 0, "y": 0,
          "props": {"fill": fill or "none", "stroke": color if weight else "none", "strokeWeight": weight or 0,
                    "strokeCap": cap, "strokeJoin": "round" if cap == "round" else "miter"}}
    return {"type": "frame", "width": w, "height": h_, "props": {"fill": "none", "stroke": "none"}, "children": [v_]}


def dot(d, fill=None, stroke=None, sw=1):
    p = {"fill": fill or "none", "stroke": stroke or "none"}
    if stroke:
        p.update(strokeWeight=sw, strokeAlign="inside")
    return {"type": "ellipse", "width": d, "height": d, "props": p}


def abs_(node, x=0, y=0):
    """Sort un nœud de la mise en page : il se pose en (x, y) dans son parent, par-dessus le reste."""
    node["props"]["absolute"] = True
    node["x"], node["y"] = x, y
    return node


def tap(node, x, y):
    """Marque l'endroit où le doigt touche : un disque posé sur `node` (centre en x, y)."""
    node["children"].append(abs_(h([dot(40, fill="#0B0C0F2E", stroke="#0B0C0F", sw=1.5)], w=40, h=40), x - 20, y - 20))
    return node


def tag11(s, solid=False, color=None, fill=None):
    """Pastille du kit, à 11 pt."""
    if solid:
        return h([t(s, size=11, weight=500, fam=MONO, color=color or C.on_inv, lh=14, upper=True, ls="6%")],
                 pad=[3, 6, 3, 6], fill=fill or C.inv, name="tag")
    col = color or C.text2
    return h([t(s, size=11, weight=500, fam=MONO, color=col, lh=14, upper=True, ls="6%")], pad=[3, 6, 3, 6],
             stroke=col, name="tag")


def ibtn(label, kind="primary", ico=None, w="fill", h_=52, size=17, trailing=None):
    """Bouton iPhone : 52 pt de haut, texte de 17 pt. accent = violet = l'action qui va partir."""
    fills = {"primary": (C.inv, C.on_inv, None), "secondary": (None, C.ink, C.ink), "ghost": (None, C.ink, None),
             "danger": (None, C.danger, C.danger), "danger-solid": (C.danger, C.bg, None),
             "accent": (C.accent, C.on_accent, None), "disabled": (C.surface, C.text3, None)}
    fill, fg, bd = fills[kind]
    kids = [ico and icon(ico, size=20, color=fg), t(label, size=size, weight=500, color=fg, lh=22), trailing]
    return h(kids, pad=[0, 16, 0, 16], gap=10, h=h_, w=w, fill=fill, stroke=bd, align="center", justify="center",
             name=f"bouton/{kind}")


def icon_btn(name, size=44, color=None, stroke=None, fill=None, isize=20):
    """Bouton carré de 44 pt (zone tactile minimale)."""
    return h([icon(name, size=isize, color=color or C.ink)], w=size, h=size, align="center", justify="center",
             stroke=stroke, fill=fill, name=f"bouton/{name}")


def ifield(label, value="", placeholder="", focus=False, mono_=False, trailing=None, help_=None, secret=False, w="fill",
           error=None):
    """Champ de saisie iPhone : 52 pt, texte de 17 pt."""
    shown = "•" * 14 if secret and value else (value or placeholder)
    val = t(shown, size=17, fam=MONO if mono_ else SANS, color=C.ink if value else C.text3, lh=24, grow=not focus)
    inner = h([val, focus and rect(2, 22, fill=C.ink), focus and grow(), trailing], pad=[0, 6 if trailing else 14, 0, 14],
              gap=2 if focus else 8, h=52, w="fill", fill=C.bg if focus else C.surface,
              stroke=C.danger if error else (C.ink if focus else C.line), sw=2 if focus else 1, align="center")
    return v([L(label), inner, error and t(error, size=14, color=C.danger, grow=True, lh=20),
              help_ and t(help_, size=14, color=C.text2, grow=True, lh=20)], gap=6, w=w, name="champ")


def itoggle(on=False):
    """Interrupteur carré, 52 × 30. Allumé = plein encre (pas de violet : un écran de réglages en aurait dix)."""
    knob = rect(22, 22, fill=C.on_inv if on else C.text2)
    return h([knob], w=52, h=30, pad=[3, 3, 3, 3], fill=C.inv if on else C.surface, stroke=C.ink if on else C.text3,
             justify="max" if on else "min", align="center", name="interrupteur")


def iseg(options, selected=0):
    """Choix exclusif, 44 pt de haut."""
    cells = []
    for i, o in enumerate(options):
        on = i == selected
        cells.append(h([t(o, size=16, weight=500, color=C.on_inv if on else C.ink, lh=22)], h=44, fill=C.inv if on else None,
                       w="fill", justify="center", align="center", stroke=C.ink if i else None, sides=(0, 0, 0, 1)))
    return h(cells, stroke=C.ink, w="fill", name="segments")


# ================================================================ le téléphone (dessiné par iOS : barre d'état, île, indicateur)
def statusbar(island=None, fg=None, offline=False):
    fg = fg or C.ink
    side = (PW - 124) / 2
    sig = h([rect(3, hh, fill=C.text3 if offline else fg, radius=1) for hh in (4, 6, 9, 12)], gap=2, align="max")
    wifi = vec("M1.2 4.4a9.6 9.6 0 0 1 13.6 0M3.7 7.1a6 6 0 0 1 8.6 0M6.3 9.8a2.4 2.4 0 0 1 3.4 0", 16, 12, fg, 1.8)
    batt = h([h([rect(19, 8, fill=fg, radius=2)], w=25, h=12, stroke=fg, radius=4, align="center", justify="center"),
              rect(1.5, 4, fill=fg, radius=1)], gap=1, align="center")
    if island == "faceid":       # Face ID en cours : l'île s'agrandit et montre le glyphe (dessiné par iOS)
        isl = v([icon("faceid", size=56, color="#FFFFFF", weight=1.6)], w=140, h=140, fill="#000000", radius=42,
                align="center", justify="center")
        side = (PW - 140) / 2
    else:
        isl = h([], w=124, h=36, fill="#000000", radius=18)
    return h([h([t("9:41", size=17, weight=600, color=fg, lh=22)], w=side, h=SB, pad=[6, 0, 0, 14], align="center",
                justify="center"),
              v([gap(11), isl]),
              h([sig, not offline and wifi, batt], w=side, h=SB, pad=[6, 14, 0, 0], gap=6, align="center",
                justify="center")],
             w=PW, align="min", name="barre d'état")


def phone(app, overlays=(), island=None, sb_fg=None, home_fg=None, offline=False):
    """Un iPhone : boîtier, écran de 393 × 852, barre d'état 9:41, Dynamic Island, indicateur d'accueil.
    `app` est une page de 393 × 852 (voir `page()`) ; `overlays` se posent par-dessus (feuilles, menus)."""
    chrome = abs_(v([statusbar(island, sb_fg, offline), vgrow(),
                     h([rect(139, 5, fill=home_fg or C.ink, radius=3)], w=PW, h=SAFE, pad=[0, 0, 8, 0], align="max",
                       justify="center")], w=PW, h=PH, name="système"))
    scr = v([app] + [abs_(o) for o in flat(overlays)] + [chrome], w=PW, h=PH, fill=C.bg, radius=47, clip=True, name="écran")
    return h([scr], pad=BEZEL, fill="#17181C", stroke="#3B3E46", radius=47 + BEZEL, name="iPhone")


def page(kids, bottom=None, safe=True, fill=None, top=None):
    """La page d'un écran : `kids` sous la barre d'état, `bottom` collé en bas, au-dessus de l'indicateur d'accueil.
    safe=False : `bottom` descend jusqu'au bord (clavier, barre d'onglets pleine)."""
    return v([rect(PW, SB, fill=top), kids, vgrow(), bottom, safe and gap(SAFE)], w=PW, h=PH, fill=fill or C.bg,
             name="page")


# ================================================================ nos barres
def sync_state(kind="ok"):
    """L'état de synchro, toujours visible. ok | push | off | conflict | busy."""
    txt, sq = {"ok": ("à jour · il y a 2 min", C.ink), "push": ("3 à envoyer", C.ink), "off": ("hors ligne", C.text3),
               "conflict": ("1 conflit", C.danger), "busy": ("synchro en cours", C.ink)}[kind]
    square = rect(8, 8, fill=sq) if kind in ("ok", "conflict") else rect(8, 8, stroke=sq)
    return h([L(txt, color=C.danger if kind == "conflict" else C.text2), square], gap=8, align="center")


def topbar(state="ok", plus=True):
    """Barre haute de l'accueil : le signe, l'état de synchro, le bouton d'ajout."""
    return v([h([mark(16), L("chjave", color=C.ink), grow(), sync_state(state), plus and icon_btn("plus")],
                h=52, w="fill", pad=[0, 8 if plus else 20, 0, 20], gap=10, align="center"), hr(C.ink)], w="fill")


def navbar(title, crumb=None, right=None, back=True):
    """Barre d'un écran poussé : retour (44 pt), fil d'Ariane en mono, titre, action à droite."""
    return v([h([back and icon_btn("left"), not back and gap(16), crumb and L(crumb + " /"),
                 t(title, size=17, weight=600, lh=24), grow(), right], h=52, w="fill", pad=[0, 8, 0, 4], gap=6,
                align="center"), hr(C.ink)], w="fill")


def modalbar(title, left="Annuler", right=None, right_on=True):
    """Barre d'une page modale : annuler à gauche, titre, action à droite."""
    lw = 104
    return v([h([h([t(left, size=17, lh=24)], w=lw, h=52, align="center"), grow(), t(title, size=17, weight=600, lh=24),
                 grow(), h([right and h([t(right, size=16, weight=500, lh=22, color=C.on_accent if right_on else C.text3)],
                                        pad=[0, 12, 0, 12], h=36, align="center",
                                        fill=C.accent if right_on else C.surface)], w=lw, h=52, align="center",
                            justify="max")], w="fill", pad=[0, 12, 0, 20], align="center"), hr(C.ink)], w="fill")


def textlink(s, color=None):
    return h([t(s, size=16, weight=500, lh=22, color=color or C.ink, under=True)], h=44, pad=[0, 8, 0, 8], align="center")


def searchbar(value="", placeholder="Chercher une entrée", focus=False, right=None):
    val = t(value or placeholder, size=17, weight=500, color=C.ink if value else C.text2, lh=24)
    return v([h([icon("search", size=20), h([val, focus and rect(2, 24, fill=C.ink)], gap=2, align="center"), grow(), right],
                h=56, w="fill", pad=[0, 20, 0, 20], gap=12, align="center"), hr(C.ink)], w="fill")


def tabbar(active=0):
    """Barre d'onglets à nous : trois cases, celle où l'on est en violet."""
    cells = []
    for i, (ic, name) in enumerate((("menu", "tout"), ("folder", "dossiers"), ("sliders", "réglages"))):
        on = i == active
        cells.append(v([icon(ic, size=20, color=C.on_accent if on else C.text2),
                        L(name, color=C.on_accent if on else C.text2)], gap=4, h=58, w="fill", align="center",
                       justify="center", fill=C.accent if on else None, stroke=C.line if i else None, sides=(0, 0, 0, 1)))
    return v([hr(C.ink), h(cells, w="fill"), rect(PW, SAFE, fill=C.bg)], w="fill", name="onglets")


def listhead(left, right=None):
    return h([L(left), grow(), right and L(right)], h=36, w="fill", pad=[0, 20, 0, 20], align="center", fill=C.surface,
             stroke=C.line, sides=(0, 0, 1, 0))


def hl(text, match=None, size=17, weight=600, color=None):
    """Un nom, avec les lettres trouvées soulignées et en encre, le reste en retrait."""
    if not match or match.lower() not in text.lower():
        return t(text, size=size, weight=weight, lh=24, color=color)
    i = text.lower().index(match.lower())
    a, b, c = text[:i], text[i:i + len(match)], text[i + len(match):]
    rest = color or C.text2
    return h([bool(a) and t(a, size=size, weight=400, lh=24, color=rest),
              t(b, size=size, weight=700, lh=24, under=True, color=color),
              bool(c) and t(c, size=size, weight=400, lh=24, color=rest)], align="center")


def row(folder, name, ident="", twofa=False, match=None, selected=False, trailing="copy", last=False, w=PW):
    """Ligne de liste : 72 pt. Toucher la ligne ouvre l'entrée ; le bouton de droite copie le mot de passe."""
    fg2 = C.on_accent if selected else C.text2
    left = v([hl(name, match, color=C.on_accent if selected else None),
              h([L(folder, color=fg2), bool(ident) and t(ident, size=16, color=fg2, lh=22)], gap=10, align="center")], gap=2)
    tr = None
    if trailing == "copy":
        tr = icon_btn("copy", stroke=C.ink if selected else C.line, fill=C.inv if selected else None,
                      color=C.on_inv if selected else C.ink)
    elif trailing == "chev":
        tr = icon("right", size=20, color=C.text2)
    line = h([left, grow(), twofa and tag11("2fa", color=C.on_accent if selected else None), tr], h=72, w=w,
             pad=[0, 14 if trailing == "copy" else 20, 0, 20], gap=12, align="center", fill=C.accent if selected else None,
             name=f"ligne/{name}")
    return v([line, not last and not selected and h([hr()], w=w, pad=[0, 0, 0, 20])], w=w)


def rows(entries, **kw):
    return [row(e[0], e[1], e[2], e[4], **kw) for e in entries]


# ================================================================ le clavier d'iOS (système)
def _key(label, w, h_=42, special=False, size=22, node=None, fill=None):
    s = S()
    return h([node or st(label, size=size, lh=26)], w=w, h=h_, fill=fill or (s.key2 if special else s.key), radius=9,
             align="center", justify="center")


def _backspace():
    return vec("M7 2.5h11v11H7L1.5 8zM10 5.5l5 5M15 5.5l-5 5", 20, 16, S().ink, 1.5)


def keyboard(kind="alpha", bar=None, ret="retour", ret_strong=False):
    """Clavier iOS simplifié (AZERTY), gris neutre, coins arrondis : c'est iOS qui le dessine.
    kind : alpha | email | num. bar : contenu de la barre de suggestions au-dessus des touches."""
    s = S()
    kw = (PW - 6 - 9 * 6) / 10
    if kind == "num":
        nw = (PW - 12 - 12) / 3
        grid = [h([_key(n, nw, 47, size=25) for n in r], gap=6) for r in (("1", "2", "3"), ("4", "5", "6"), ("7", "8", "9"))]
        grid.append(h([rect(nw, 47), _key("0", nw, 47, size=25), h([_backspace()], w=nw, h=47, align="center", justify="center")],
                      gap=6))
        keys = v(grid, gap=7, pad=[8, 6, 4, 6], w=PW, align="center")
    else:
        r1 = h([_key(c, kw) for c in "azertyuiop"], gap=6)
        r2 = h([_key(c, kw) for c in "qsdfghjklm"], gap=6)
        r3 = h([_key("⇧", 43, special=True, size=19), grow(), h([_key(c, kw) for c in "wxcvbn'"], gap=6), grow(),
                _key("", 43, special=True, node=_backspace())], w=PW - 6)
        retk = _key(ret, 92, special=not ret_strong, size=16, fill=s.ink if ret_strong else None,
                    node=st(ret, size=16, lh=22, color=s.card) if ret_strong else None)
        if kind == "email":
            r4 = h([_key("123", 44, special=True, size=16), h([st("espace", size=16, lh=22)], w="fill", h=42, fill=s.key,
                                                             radius=9, align="center", justify="center"),
                    _key("@", kw), _key(".", kw), retk], gap=6, w=PW - 6)
        else:
            r4 = h([_key("123", 92, special=True, size=16),
                    h([st("espace", size=16, lh=22)], w="fill", h=42, fill=s.key, radius=9, align="center", justify="center"),
                    retk], gap=6, w=PW - 6)
        keys = v([r1, r2, r3, r4], gap=11, pad=[8, 3, 4, 3], w=PW, align="center")
    globe = vec("M11 2a9 9 0 1 0 0 18a9 9 0 1 0 0 -18M2 11h18M11 2c-3.2 2.6 -3.2 15.4 0 18M11 2c3.2 2.6 3.2 15.4 0 18", 22, 22,
                s.text2, 1.4)
    mic = vec("M8 1.5a3 3 0 0 1 3 3v5a3 3 0 0 1 -6 0v-5a3 3 0 0 1 3 -3M2.5 9.5a5.5 5.5 0 0 0 11 0M8 15v4.5", 16, 21, s.text2, 1.5)
    foot = h([globe, grow(), mic], w=PW, h=36 + SAFE, pad=[4, 28, SAFE, 28], align="center")
    return v([bar, keys, foot], w=PW, fill=s.kb, radius=[26, 26, 0, 0], name="clavier iOS")


def key_glyph(color=None, size=22):
    """La clé des mots de passe d'iOS (arrondie)."""
    return vec("M7 5a5 5 0 1 0 0 10a5 5 0 1 0 0 -10M12 10h9M18 10v3.5M21 10v2.5", size, size * 20 / 22, color or S().ink, 1.7)


def qbar(suggestions=(), keyicon=True):
    """Barre de suggestions du remplissage automatique (dessinée par iOS).
    suggestions : [(ligne 1, ligne 2)]. La clé ouvre la liste complète."""
    s = S()
    cells = []
    for i, (a, b) in enumerate(suggestions):
        cells.append(v([st(a, size=15, weight=600, lh=20), st(b, size=12, color=s.text2, lh=16)], w="fill", h=40,
                       align="center", justify="center", fill=s.key, radius=12))
    if not suggestions:
        cells.append(h([key_glyph(size=20), st("Mots de passe", size=15, weight=500, lh=20)], w="fill", h=40, gap=8,
                       align="center", justify="center"))
    return h([cells, suggestions and keyicon and h([key_glyph()], w=44, h=40, align="center", justify="center")],
             w=PW, h=52, pad=[8, 8, 4, 8], gap=6, align="center", name="barre de suggestions")


# ================================================================ feuilles
def sheet(kids, pad=20, gap_=16, dim=True):
    """Feuille à nous, qui monte du bas : angles droits, filet d'encre de 2 px en tête."""
    panel = v([hr(C.ink, 2), v(kids, pad=[pad, pad, pad, pad], gap=gap_, w="fill"), gap(SAFE)], w=PW, fill=C.bg,
              name="feuille")
    return v([vgrow(), panel], w=PW, h=PH, fill=S().dim if dim else None, name="voile")


def sys_sheet(content, top=62):
    """Feuille présentée par iOS (cadre arrondi et poignée au système), contenu à nous ou au système."""
    grab = h([rect(36, 5, fill=S().text3, radius=3)], w=PW, h=18, align="center", justify="center")
    panel = v([grab, content], w=PW, h=PH - top, fill=C.bg, radius=[38, 38, 0, 0], clip=True, name="feuille iOS")
    return v([gap(top), panel], w=PW, h=PH, fill=S().dim, name="voile")


# ================================================================ planches : une rangée de téléphones
def scr(title, node, note, sys=None, tags=(), w=FW):
    n = screen(title, node, note=fr(note), w=w, tags=tags, sys=fr(sys))
    n["children"][0]["props"]["sizingV"] = "fixed"      # même hauteur d'en-tête avec ou sans pastille
    n["children"][0]["height"] = 20
    return n


def strip(screens, arrows=False):
    """Une rangée d'écrans. arrows=True : une flèche entre deux cases, comme une bande dessinée."""
    if not arrows:
        return h(screens, gap=GAP, align="min")
    kids = []
    for i, s_ in enumerate(screens):
        if i:
            kids.append(v([gap(420), t("→", size=28, weight=500, color=LIGHT.ink, lh=32)], w=GAP, align="center"))
        kids.append(s_)
    return h(kids, gap=0, align="min")


# ================================================================ 1. Ouvrir et trouver
def s_locked():
    body = v([gap(150), mark(72), gap(28), t("Chjave", size=34, weight=500, lh=40, ls="-1%"), gap(6),
              L("verrouillé · 23 entrées"), gap(64),
              t("Regarde ton iPhone pour ouvrir.", size=17, color=C.text2, lh=24)], w=PW, align="center")
    foot = v([ibtn("Déverrouiller avec Face ID", "accent", ico="faceid"),
              h([textlink("Saisir la passphrase")], w="fill", justify="center")], gap=4, pad=[0, 20, 8, 20], w=PW)
    return phone(page([body], bottom=foot), island="faceid")


def s_home(state="ok", n=8):
    lst = v([listhead("récents d'abord", f"{TOTAL} entrées"), rows(ENTRIES[:n])], w=PW, h=BODY - 52 - 1 - 56 - 1 - 59, clip=True)
    return phone(page([topbar(state), searchbar(), lst], bottom=tabbar(0), safe=False))


def s_search():
    q = "git"
    found = [e for e in ENTRIES if q in e[1]]
    res = [row(e[0], e[1], e[2], e[4], match=q, selected=(i == 0)) for i, e in enumerate(found)]
    lst = v([listhead("4 résultats", f"sur {TOTAL}"), res], w=PW)
    return phone(page([topbar("ok", plus=False),
                       searchbar(q, focus=True, right=icon_btn("x", color=C.text2)), lst],
                      bottom=keyboard("alpha", ret="accéder", ret_strong=True), safe=False), home_fg=S().ink)


def folder_row(name, n, shared, last=False):
    who = h([avatar("MG", 24, solid=True), shared and avatar("AM", 24)], gap=4)
    left = v([t(name, size=17, weight=600, lh=24),
              h([L(f"{n} entrées"), shared and L("· partagé"), not shared and L("· à toi seul")], gap=6)], gap=2)
    line = h([icon("folder", size=20), left, grow(), who, icon("right", size=20, color=C.text2)], h=72, w=PW,
             pad=[0, 16, 0, 20], gap=14, align="center")
    return v([line, not last and h([hr()], w=PW, pad=[0, 0, 0, 20])], w=PW)


def s_folders():
    lst = v([listhead("4 dossiers", f"{TOTAL} entrées"),
             [folder_row(n, c, sh, last=(i == 3)) for i, (n, c, sh) in enumerate(FOLDERS)], hr(),
             h([t("Un dossier est un répertoire de ton dépôt. Ses noms sont visibles dans Git ; son contenu est chiffré.",
                  size=16, color=C.text2, lh=23, grow=True)], pad=[16, 20, 16, 20], w=PW)], w=PW)
    return phone(page([topbar("ok"), lst], bottom=tabbar(1), safe=False))


def sec_open():
    return section(
        "1 · Ouvrir et trouver",
        "Du verrou à l'entrée en deux gestes. La recherche est en haut, la liste suit l'usage, l'état de la synchro ne quitte pas l'écran.",
        [strip([
            scr("01 Verrouillé", s_locked(),
                "À l'ouverture, Face ID part tout seul : aucun bouton à toucher. Le bouton violet relance l'essai s'il échoue ; "
                "la passphrase reste le recours. Rien du coffre n'est affiché avant, pas même un nom.",
                sys="Le glyphe Face ID dans la Dynamic Island, la barre d'état et l'indicateur d'accueil sont dessinés par iOS."),
            scr("02 Accueil", s_home(),
                "Les entrées utilisées le plus récemment en premier : celle qu'on cherche est presque toujours dans les trois premières. "
                "Toucher la ligne ouvre l'entrée ; le carré de droite copie le mot de passe sans l'ouvrir (un geste, un résultat). "
                "L'état de la synchro est en haut à droite, en toutes lettres."),
            scr("03 Recherche", s_search(),
                "Le champ prend le focus dès qu'on le touche. Les lettres trouvées sont soulignées. Le premier résultat est en violet : "
                "c'est lui que la touche retour copie, comme ↵ sur Mac.",
                sys="Clavier iOS. Le libellé de la touche retour se choisit dans une liste fixée par iOS (« accéder », « rechercher », « OK »…) : "
                    "on ne peut pas y écrire « copier »."),
            scr("04 Dossiers", s_folders(),
                "Les dossiers du dépôt, tels quels. Les carrés disent qui peut déchiffrer : MG seul, ou MG et AM. "
                "La phrase du bas rappelle une fois ce que Git laisse voir (défaut n° 7)."),
        ])])


# ================================================================ 2. Une entrée
def drow(label, value, trailing=None, right=None, extra=None, last=False):
    """Ligne de détail : étiquette mono, valeur, actions de 44 pt à droite. Toucher la ligne copie la valeur."""
    head = h([L(label), grow(), right], w="fill", align="center")
    line = h([v([head, value, extra], gap=4, w="fill"), trailing], w=PW, pad=[14, 10 if trailing else 20, 14, 20], gap=4,
             align="center")
    return v([line, not last and h([hr()], w=PW, pad=[0, 0, 0, 20])], w=PW)


def itoast(title, sub, frac=0.78):
    """Confirmation de copie : contraste inversé, compte à rebours en violet."""
    body = h([rect(12, 12, fill=C.accent_inv), v([L(title, color=C.on_inv), t(sub, size=16, color=C.on_inv2, lh=22)], gap=2)],
             gap=12, pad=[14, 16, 14, 16], w="fill", align="min")
    return v([body, progress(frac, w=PW - 32, color=C.accent_inv, track=C.on_inv2, height=4)], w=PW - 32, fill=C.inv,
             name="confirmation")


def detail_body(revealed=False, secs=18):
    pw = (mono(EXAMPLE_PASSWORD, size=17, lh=24) if revealed else
          t("•" * 20, size=17, fam=MONO, lh=24, ls="6%"))
    eye = icon_btn("eyeoff" if revealed else "eye")
    code = v([otp_code(EXAMPLE_OTP, size=40), gap(8), progress(secs / 30, w=PW - 40 - 58)], w="fill")
    return [
        navbar("github", crumb="mindlet", right=textlink("Modifier")),
        drow("mot de passe", pw, trailing=h([eye, icon_btn("copy")])),
        drow("identifiant", t("contact@exemple.fr", size=17, lh=24), trailing=icon_btn("copy")),
        drow("adresse", t("github.com", size=17, lh=24), trailing=icon_btn("ext")),
        drow("code 2fa", code, trailing=icon_btn("copy"), right=L(f"expire dans {secs} s")),
        drow("notes", t("Compte de l'organisation. Les codes de secours sont dans mindlet/github-secours.", size=16,
                        color=C.text2, lh=23, grow=True), last=True),
        hr(),
        h([L("modifié le 12 nov. par AM"), grow(), L("mindlet/github.gpg")], w=PW, pad=[12, 20, 12, 20]),
    ]


def detail_actions():
    return v([hr(C.ink), h([ibtn("Copier le mot de passe", "accent"),
                            ibtn("Code 2FA", "secondary", w=120)], gap=8, pad=[12, 16, 12, 16], w=PW)], w=PW, fill=C.bg)


def s_detail():
    return phone(page(detail_body(), bottom=detail_actions()))


def s_copied():
    toast_layer = v([vgrow(), h([itoast("mot de passe copié", "mindlet/github · effacé dans 45 s")], pad=[0, 16, 0, 16]),
                     gap(SAFE + 77 + 12)], w=PW, h=PH)
    return phone(page(detail_body(revealed=True, secs=11), bottom=detail_actions()), overlays=[toast_layer])


def sys_menu(items, w=264):
    """Menu contextuel d'iOS (arrondi, gris neutre). Les icônes sont les nôtres : c'est l'app qui les fournit."""
    s = S()
    kids = []
    for i, it in enumerate(items):
        if it == "-":
            kids.append(rect(w, 8, fill=s.field))
            continue
        ic, label, danger = it
        col = "#B3261E" if danger else s.ink
        kids.append(h([icon(ic, size=20, color=col), st(label, size=17, color=col, lh=22)], h=48, w=w, pad=[0, 18, 0, 18],
                      gap=14, align="center", stroke=s.sep if kids and items[i - 1] != "-" else None, sides=(1, 0, 0, 0)))
    return v(kids, w=w, fill=s.card, radius=22, clip=True, effects=shadow(12, 40, "40"), name="menu iOS")


def s_longpress():
    e = ENTRIES[0]
    preview = v([row(e[0], e[1], e[2], e[4], w=PW - 24, last=True)], w=PW - 24, fill=C.bg, radius=18, clip=True,
                effects=shadow(10, 30, "33"))
    menu = sys_menu([("copy", "Copier le mot de passe", False), ("clock", "Copier le code 2FA", False),
                     ("user", "Copier l'identifiant", False), "-", ("pencil", "Modifier", False),
                     ("folder", "Déplacer…", False), "-", ("trash", "Supprimer", True)])
    veil = v([gap(SB + 53 + 57 + 37 - 4), preview, gap(10), menu], w=PW, h=PH, pad=[0, 12, 0, 12], fill="#0B0C0F73")
    return phone(page([topbar(), searchbar(), v([listhead("récents d'abord", f"{TOTAL} entrées"), rows(ENTRIES[:8])],
                                               w=PW, h=BODY - 52 - 1 - 56 - 1 - 59, clip=True)], bottom=tabbar(0), safe=False),
                 overlays=[veil], sb_fg=C.ink)


def swipe_cell(ic, label, fill, fg, w=76):
    return v([icon(ic, size=20, color=fg), L(label, color=fg)], w=w, h=72, gap=6, fill=fill, align="center", justify="center")


def s_swipe():
    e = ENTRIES[0]
    left = v([t(e[1], size=17, weight=600, lh=24), h([L(e[0]), t("contact@…", size=16, color=C.text2, lh=22)], gap=10,
                                                      align="center")], gap=2)
    swiped = h([h([left], w=PW - 3 * 76, h=72, pad=[0, 0, 0, 20], align="center", clip=True),
                swipe_cell("clock", "code", C.inv, C.on_inv), swipe_cell("pencil", "modifier", C.surface, C.ink),
                swipe_cell("trash", "supprimer", C.danger, C.bg)], w=PW, h=72)
    tap(swiped, PW - 3 * 76 - 26, 24)
    lst = v([listhead("récents d'abord", f"{TOTAL} entrées"), swiped, hr(), rows(ENTRIES[1:8])], w=PW,
            h=BODY - 52 - 1 - 56 - 1 - 59, clip=True)
    return phone(page([topbar(), searchbar(), lst], bottom=tabbar(0), safe=False))


def sec_entry():
    return section(
        "2 · Une entrée",
        "Tout ce qu'un compte contient sur un seul écran : mot de passe, identifiant, adresse, code 2FA, notes. Chaque ligne se copie d'un toucher.",
        [strip([
            scr("05 Détail", s_detail(),
                "Le mot de passe reste masqué ; l'œil le révèle. Toucher une ligne copie sa valeur. Les deux actions les plus fréquentes "
                "sont en bas, sous le pouce : le mot de passe en violet, le code 2FA à côté. Le code se lit de loin et montre le temps qu'il lui reste."),
            scr("06 Copié, et on le dit", s_copied(),
                "Après la copie, un bandeau dit ce qui est dans le presse-papiers et pour combien de temps. Ici le mot de passe a été révélé : "
                "en mono, pour distinguer 0 et O, l et 1.",
                sys="iOS permet de donner une date d'expiration au contenu copié et de le garder sur l'appareil (UIPasteboard : expirationDate, localOnly). "
                    "Ce qu'iOS affiche dans l'autre app au moment de coller n'est pas à nous."),
            scr("07 Appui long", s_longpress(),
                "Un appui long sur une ligne donne toutes les actions sans ouvrir l'entrée. L'ordre suit la fréquence ; "
                "« Supprimer » est séparé et demande une confirmation.",
                sys="Le menu contextuel est celui d'iOS : forme, flou, retour haptique et lecture par VoiceOver sont gratuits. Nous fournissons les libellés et les icônes."),
            scr("08 Balayage", s_swipe(),
                "Balayer vers la gauche découvre trois actions. Aller au bout du geste copie le code 2FA, l'action la plus courante après le mot de passe. "
                "Tout ce qui est ici existe aussi dans l'appui long : le balayage est un raccourci, jamais le seul chemin."),
        ])])


# ================================================================ 3. Écrire
def form(kids, h_=None):
    return v(kids, pad=[20, 20, 20, 20], gap=16, w=PW, h=h_, clip=bool(h_))


def path_fields(folder, name, focus=False):
    pick = v([L("dossier"), h([t(folder, size=17, lh=24), grow(), icon("down", size=20)], h=52, w="fill", pad=[0, 12, 0, 14],
                              align="center", fill=C.surface, stroke=C.line)], gap=6, w=136)
    return h([pick, ifield("nom", name, focus=focus)], gap=12, w="fill", align="max")


def small_btn(label, ico=None):
    return h([ico and icon(ico, size=16), t(label, size=16, weight=500, lh=22)], h=40, pad=[0, 12, 0, 12], gap=6,
             stroke=C.ink, align="center", fill=C.bg)


def s_new():
    f = form([
        path_fields("mindlet", "linear"),
        ifield("identifiant", "contact@exemple.fr"),
        ifield("mot de passe", "x", secret=True, trailing=h([icon_btn("eye"), small_btn("Générer", "bolt")], align="center")),
        ifield("adresse", "linear.app", help_="Sert au remplissage automatique dans Safari et dans les apps."),
        ibtn("Ajouter un code 2FA", "secondary", ico="scan"),
        banner_i("Le nom « mindlet/linear » sera lisible dans le dépôt Git. Tout le reste est chiffré."),
    ])
    return page([modalbar("Nouvelle entrée", right="Enregistrer"), f])


def banner_i(text, kind="info"):
    col = {"info": C.ink, "warn": C.warn, "danger": C.danger, "ok": C.accent}[kind]
    ic = {"info": "info", "warn": "warn", "danger": "warn", "ok": "check"}[kind]
    return h([icon(ic, size=20), t(text, size=16, lh=22, grow=True)], gap=12, pad=[12, 14, 12, 16], w="fill", align="min",
             fill=C.surface, stroke=col, sides=(0, 0, 0, 4), name=f"bandeau/{kind}")


def slider(frac, w):
    a = round((w - 20) * frac)
    return h([rect(a, 2, fill=C.ink), rect(20, 20, fill=C.ink), rect(w - 20 - a, 2, fill=C.line)], w=w, h=44, align="center")


def opt_row(label, on):
    return h([t(label, size=17, lh=24), grow(), itoggle(on)], h=48, w="fill", align="center", stroke=C.line,
             sides=(0, 0, 1, 0))


def s_generator():
    w = PW - 40
    preview = h([mono(EXAMPLE_PASSWORD, size=19, lh=28, weight=500), grow(), icon_btn("sync")], h=60, w="fill",
                pad=[0, 6, 0, 16], align="center", stroke=C.ink)
    sh = sheet([
        h([L("générateur", color=C.ink), grow(), icon_btn("x")], w="fill", align="center"),
        preview,
        h([meter(4, w=140), L("très fort · 131 bits")], gap=12, align="center"),
        iseg(["Aléatoire", "Mots", "Code PIN"], 0),
        v([h([L("longueur"), grow(), mono("20", size=17, lh=24, weight=500)], w="fill", align="center"), slider(0.36, w)],
          w="fill"),
        v([opt_row("Chiffres", True), opt_row("Symboles", True)], w="fill"),
        ibtn("Utiliser ce mot de passe", "accent"),
    ], gap_=14)
    return phone(s_new(), overlays=[sh])


def faux_qr(n=25, m=6, fg="#0B0C0F", bg="#F5F3EC"):
    """Un faux QR code (motif arbitraire, illisible) pour figurer ce que voit l'appareil photo."""
    def finder(x, y):
        for ox, oy in ((0, 0), (n - 7, 0), (0, n - 7)):
            dx, dy = x - ox, y - oy
            if 0 <= dx < 7 and 0 <= dy < 7:
                return dx in (0, 6) or dy in (0, 6) or (2 <= dx <= 4 and 2 <= dy <= 4)
            if -1 <= dx < 8 and -1 <= dy < 8:
                return False
        return None
    seed, grid = 7, []
    for y in range(n):
        cells, x = [], 0
        while x < n:
            f = finder(x, y)
            if f is None:
                seed = (seed * 1103515245 + 12345) % 2 ** 31
                f = (seed >> 16) % 5 < 2
            run = 1                       # on regroupe les modules voisins de même couleur
            while x + run < n:
                g = finder(x + run, y)
                if g is None:
                    s2 = (seed * 1103515245 + 12345) % 2 ** 31
                    g = (s2 >> 16) % 5 < 2
                    if g != f:
                        break
                    seed = s2
                elif g != f:
                    break
                run += 1
            cells.append(rect(run * m, m, fill=fg if f else bg))
            x += run
        grid.append(h(cells))
    return v(grid, pad=m * 2, fill=bg)


def s_scan():
    cam = "#23262C"
    corners = vec("M2 36V2h34M182 2h34v34M216 182v34h-34M36 216H2v-34", 218, 218, LAVANDE, 3, cap="square")
    qr = faux_qr()
    view = v([gap(40), v([qr], pad=22, name="mire"), gap(20),
              t("Vise le QR code que le site affiche.", size=17, color="#F5F3EC", lh=24)], w=PW, h=420, fill=cam,
             align="center")
    abs_(corners, (PW - 218) / 2, 40)
    view["children"].append(corners)
    head = v([h([h([t("Annuler", size=17, lh=24, color="#F5F3EC")], w=104, h=52, align="center"), grow(),
                 t("Ajouter un code 2FA", size=17, weight=600, lh=24, color="#F5F3EC"), grow(), gap(104)], w=PW,
                pad=[0, 12, 0, 20], align="center")], w=PW, fill=cam)
    found = v([hr(C.ink, 2),
               v([h([L("reconnu", color=C.ink), grow(), L("totp · 6 chiffres · 30 s")], w="fill"),
                  t("GitHub · contact@exemple.fr", size=17, weight=600, lh=24),
                  h([otp_code(EXAMPLE_OTP, size=34), grow(), L("le site va te le demander")], w="fill", align="center"),
                  progress(0.6, w=PW - 40),
                  gap(2),
                  ibtn("Ajouter à mindlet/github", "accent", ico="check"),
                  h([textlink("Saisir la clé à la main")], w="fill", justify="center")], pad=[16, 20, 4, 20], gap=10, w=PW),
               gap(SAFE)], w=PW, fill=C.bg)
    return phone(page([head, view], bottom=found, fill=cam, safe=False), sb_fg="#F5F3EC")


def edit_fields(focus=False):
    return [
        path_fields("mindlet", "github"),
        ifield("identifiant", "contact@exemple.fr", focus=focus),
        ifield("mot de passe", "x", secret=True, trailing=h([icon_btn("eye"), small_btn("Générer", "bolt")], align="center")),
        ifield("adresse", "github.com"),
        v([L("code 2fa"), h([t("Configuré", size=17, lh=24), tag11("totp"), grow(), small_btn("Remplacer", "scan")], h=52,
                            w="fill", pad=[0, 6, 0, 14], gap=10, align="center", fill=C.surface, stroke=C.line)], gap=6,
          w="fill"),
        ifield("notes", "Compte de l'organisation. Les codes de sec…"),
    ]


def s_edit():
    kb_h = 8 + 4 + 4 * 42 + 3 * 11 + 36 + SAFE
    f = form(edit_fields(focus=True), h_=PH - SB - 53 - kb_h)
    return phone(page([modalbar("Modifier", right="Enregistrer"), f], bottom=keyboard("email"), safe=False), home_fg=S().ink)


def s_delete():
    base = page([modalbar("Modifier", right="Enregistrer", right_on=False),
                 form(edit_fields()[2:] + [ibtn("Supprimer l'entrée", "danger", ico="trash")])])
    sh = sheet([
        L("suppression", color=C.danger),
        t("Supprimer mindlet/github ?", size=24, weight=500, lh=30, ls="-1%"),
        t("L'entrée disparaît de cet iPhone, puis de ton Mac et des appareils d'Anthony à la prochaine synchro. "
          "Son code 2FA part avec elle : vérifie que tu as les codes de secours.", size=16, color=C.text2, lh=23, grow=True),
        banner_i("Elle reste dans l'historique Git : on peut la retrouver depuis le Mac."),
        gap(2),
        ibtn("Supprimer l'entrée", "danger-solid", ico="trash"),
        ibtn("Annuler", "secondary"),
    ], gap_=12)
    return phone(base, overlays=[sh])


def sec_write():
    return section(
        "3 · Écrire",
        "Créer, générer, ajouter un code 2FA, modifier, supprimer. Un compte = une entrée : tout se saisit au même endroit.",
        [strip([
            scr("09 Nouvelle entrée", phone(s_new()),
                "Cinq champs, dans l'ordre où on les a sous la main. Le dossier se choisit, le nom se tape. « Générer » évite d'inventer un mot de passe. "
                "Le bandeau dit une fois ce que Git laisse voir (défaut n° 7). « Enregistrer » est le seul violet : c'est ce qui va partir."),
            scr("10 Générateur", s_generator(),
                "Une feuille monte du bas, le formulaire reste visible derrière. Trois modes : aléatoire, mots (plus facile à dicter), code PIN. "
                "La force est calculée en bits, pas en adjectifs seuls. Un bouton, qui dit ce qu'il fait."),
            scr("11 Ajouter un code 2FA", s_scan(),
                "On scanne le QR code du site : pas de clé à recopier. Avant d'enregistrer, Chjave montre le code qu'il calcule : "
                "c'est celui que le site demande pour valider, on n'a plus à chercher. La saisie à la main reste possible.",
                sys="L'image de l'appareil photo et la demande d'accès (une alerte d'iOS, une seule fois) ne sont pas à nous."),
            scr("12 Modifier", s_edit(),
                "Le même formulaire que la création, déjà rempli. Changer le dossier déplace l'entrée. Le champ actif a un filet d'encre de 2 px ; "
                "le clavier montre @ et le point parce que le champ est déclaré comme une adresse.",
                sys="Clavier iOS (variante « adresse e-mail »)."),
            scr("13 Supprimer", s_delete(),
                "La suppression se confirme dans une feuille qui dit les conséquences : chez qui l'entrée disparaît, et ce qu'il en reste. "
                "Le bouton est en brique et répète le verbe. Aucun violet ici : rien d'heureux ne va partir."),
        ])])


# ================================================================ 4. Remplissage automatique
# Safari, la page web et l'app tierce : ni à nous ni à iOS. On les dessine en gris neutre, comme le système.
def safari(body, bottom="toolbar", url="github.com"):
    s = S()
    lock = vec("M2.5 6.5h8v6h-8zM4.3 6.5V4.4a2.2 2.2 0 0 1 4.4 0v2.1", 13, 14, s.text2, 1.4)
    reload_ = vec("M13 8a5.5 5.5 0 1 1 -1.6 -3.9M13 2v3h-3", 16, 16, s.text2, 1.5)
    addr = h([gap(16), grow(), lock, st(url, size=16, lh=22), grow(), reload_], h=44, w=PW - 24, pad=[0, 14, 0, 14], gap=6,
             fill=s.card, radius=22, align="center")
    top = v([addr], pad=[2, 12, 10, 12], w=PW, fill=s.bg, stroke=s.sep, sides=(0, 0, 1, 0))
    if bottom == "toolbar":
        g = s.text2
        back = vec("M10 3L4 9l6 6", 14, 18, s.ink, 1.8)
        fwd = vec("M4 3l6 6l-6 6", 14, 18, s.text3, 1.8)
        share = vec("M9 12V2M5.5 5.5L9 2l3.5 3.5M3 9v8h12V9", 18, 19, g, 1.6)
        book = vec("M2 3.5h5.5c1 0 1.5.6 1.5 1.5v10c0-.8-.6-1.5-1.5-1.5H2zM16 3.5h-5.5c-1 0-1.5.6-1.5 1.5v10c0-.8.6-1.5 1.5-1.5H16z", 18, 18, g, 1.5)
        tabs = vec("M2 6h10v10H2zM6 6V2h10v10h-4", 18, 18, g, 1.5)
        bottom = v([h([back, fwd, share, book, tabs], h=48, w=PW, pad=[0, 28, 0, 28], justify="spaceBetween",
                      align="center"), gap(SAFE)], w=PW, fill=s.bg, stroke=s.sep, sides=(1, 0, 0, 0))
    return page([top, body], bottom=bottom, safe=False, fill=s.web, top=s.bg)


def web_input(value="", active=False, filled=False, w=PW - 48, secret=False):
    s = S()
    shown = "•" * 12 if secret and value else value
    return h([st(shown, size=17, lh=24), active and rect(2, 22, fill=s.ink)], h=44, w=w, pad=[0, 12, 0, 12], gap=1,
             fill=s.filled if filled and value else s.web, stroke=s.ink if active else s.sep, sw=2 if active else 1,
             radius=8, align="center", name="champ web")


def web_login(user="", pw="", active=None, filled=False, h_=None, tap_on=None):
    """La page de connexion d'un site (ici github.com), en fil de fer neutre."""
    s = S()
    w = PW - 48
    f_user = web_input(user, active == "user", filled)
    f_pw = web_input(pw, active == "pw", filled, secret=True)
    button = h([st("Sign in", size=16, weight=600, color=s.card, lh=22)], h=44, w=w, fill="#3A3A3C", radius=8,
               align="center", justify="center")
    if tap_on == "user":
        tap(f_user, w - 60, 22)
    if tap_on == "button":
        tap(button, w / 2 + 60, 22)
    return v([gap(20), dot(40, fill=s.ink), gap(12), st("Sign in to GitHub", size=24, weight=300, lh=30), gap(16),
              v([st("Username or email address", size=15, lh=20), f_user], gap=6), gap(14),
              v([h([st("Password", size=15, lh=20), grow(), st("Forgot password?", size=14, color=s.text2, lh=20, under=True)],
                   w=w), f_pw], gap=6), gap(16), button, gap(20),
              st("New to GitHub? Create an account", size=14, color=s.text2, lh=20)], w=PW, h=h_, clip=bool(h_),
             align="center", fill=s.web, name="page web")


KB_H = 8 + 4 + 4 * 42 + 3 * 11 + 36 + SAFE     # hauteur du clavier alphabétique, zone d'accueil comprise
QB_H = 52                                      # barre de suggestions
WEB_KB = PH - SB - 57 - KB_H - QB_H            # hauteur visible d'une page web quand le clavier est là
SUG = ("contact@exemple.fr", "github.com — Chjave")


def s_af_1():
    return phone(safari(web_login(tap_on="user")))


def s_af_2(island=None, with_tap=True):
    bar = qbar([SUG])
    if with_tap:
        tap(bar["children"][0], 288, 20)
    return phone(safari(web_login(active="user", h_=WEB_KB), bottom=keyboard("email", bar=bar)), island=island,
                 home_fg=S().ink)


def s_af_4():
    return phone(safari(web_login(user="contact@exemple.fr", pw="x", filled=True, tap_on="button")))


def ext_head(site, right="Annuler"):
    """En-tête de notre extension : le signe, le site demandé, annuler."""
    return v([h([mark(16), L("chjave · remplir", color=C.ink), L(site), grow(), textlink(right)], h=48, w=PW,
                pad=[0, 12, 0, 20], gap=10, align="center"), hr(C.ink)], w=PW)


def xrow(folder, name, ident, twofa=False, selected=False, match=None, when=None, last=False):
    """Ligne de l'extension : toucher la ligne remplit. Pas de bouton de copie ici."""
    fg2 = C.on_accent if selected else C.text2
    left = v([hl(name, match, color=C.on_accent if selected else None),
              h([L(folder, color=fg2), bool(ident) and t(ident, size=16, color=fg2, lh=22)], gap=10, align="center")], gap=2)
    line = h([left, grow(), twofa and tag11("2fa", color=C.on_accent if selected else None),
              when and L(when, color=fg2)], h=72, w=PW,
             pad=[0, 20, 0, 20], gap=12, align="center", fill=C.accent if selected else None)
    return v([line, not last and not selected and h([hr()], w=PW, pad=[0, 0, 0, 20])], w=PW)


def s_af_multi():
    content = v([
        ext_head("github.com"),
        searchbar(placeholder="Chercher dans le coffre"),
        listhead("pour github.com · dernier utilisé d'abord", "2"),
        xrow("mindlet", "github", "contact@exemple.fr", True, selected=True),
        xrow("perso", "github", "mehdi-perso", True, last=True),
        listhead("tout le coffre", f"{TOTAL} entrées"),
        [xrow(e[0], e[1], e[2], e[4]) for e in ENTRIES[1:6]],
    ], w=PW)
    tap(content["children"][3]["children"][0], 268, 36)
    base = safari(web_login(active="user", h_=WEB_KB), bottom=keyboard("email", bar=qbar([SUG])))
    return phone(base, overlays=[sys_sheet(content)], home_fg=C.ink)


def web_simple(title, fields, button, h_=None, logo=True):
    """Une page de connexion quelconque (autre site)."""
    s = S()
    w = PW - 48
    kids = [gap(20), logo and rect(40, 40, fill=s.text3, radius=10), gap(12), st(title, size=24, weight=300, lh=30), gap(16)]
    for label, val, active in fields:
        kids += [v([st(label, size=15, lh=20), web_input(val, active)], gap=6), gap(14)]
    kids += [h([st(button, size=16, weight=600, color=s.card, lh=22)], h=44, w=w, fill="#3A3A3C", radius=8, align="center",
               justify="center")]
    return v(kids, w=PW, h=h_, clip=bool(h_), align="center", fill=s.web)


def checkrow(label, on=True):
    b = h([on and icon("check", size=16, color=C.on_inv, weight=2)], w=24, h=24, fill=C.inv if on else None, stroke=C.ink,
          align="center", justify="center")
    return h([b, t(label, size=16, lh=22, grow=True)], gap=12, w=PW, pad=[11, 20, 11, 20], align="center", fill=C.surface,
             stroke=C.line, sides=(1, 0, 0, 0))


def s_af_none():
    q = "atel"
    content = v([
        ext_head("atelier.exemple"),
        searchbar(q, focus=True, right=icon_btn("x", color=C.text2)),
        h([icon("info", size=20), t("Aucune entrée n'a l'adresse atelier.exemple. Cherche-la par son nom.", size=16, lh=22,
                                    grow=True)], w=PW, pad=[12, 20, 12, 20], gap=12, fill=C.surface, stroke=C.line,
          sides=(0, 0, 1, 0)),
        xrow("clients", "wordpress-atelier", "admin", match=q, selected=True),
        xrow("clients", "gitea-atelier", "admin", match=q, last=True),
        vgrow(),
        checkrow("Retenir atelier.exemple dans l'entrée choisie"),
        keyboard("alpha", ret="accéder", ret_strong=True),
    ], w=PW, h=PH - 62 - 18)
    base = safari(web_simple("Connexion", [("Identifiant", "", True), ("Mot de passe", "", False)], "Se connecter"),
                  url="atelier.exemple")
    return phone(base, overlays=[sys_sheet(content)], home_fg=S().ink)


def s_af_otp():
    s = S()
    w = PW - 48
    code = web_input("", True)
    body = v([gap(20), dot(40, fill=s.ink), gap(12), st("Two-factor authentication", size=24, weight=300, lh=30), gap(16),
              v([st("Authentication code", size=15, lh=20), code], gap=6), gap(14),
              h([st("Verify", size=16, weight=600, color=s.card, lh=22)], h=44, w=w, fill="#3A3A3C", radius=8, align="center",
                justify="center"), gap(14),
              st("Open your two-factor authenticator app to view your authentication code.", size=14, color=s.text2, lh=20,
                 w=w, align="center")], w=PW, align="center", fill=s.web)
    bar = qbar([("contact@exemple.fr", "Code de validation — Chjave")])
    tap(bar["children"][0], 288, 20)
    return phone(safari(body, bottom=keyboard("num", bar=bar)), home_fg=S().ink)


def s_af_app():
    """Une app tierce quelconque : son écran de connexion n'est ni à nous ni à iOS."""
    s = S()
    w = PW - 48

    def inp(label, active=False):
        return h([st(label, size=17, color=s.text3, lh=24), active and rect(2, 22, fill=s.ink)], h=52, w=w, pad=[0, 16, 0, 16],
                 gap=1, fill=s.card, radius=14, stroke=s.ink if active else None, sw=2, align="center")
    body = v([gap(36), rect(64, 64, fill=s.text3, radius=16), gap(16), st("Connexion", size=28, weight=700, lh=34), gap(4),
              st("App du tableau de bord Stripe (exemple)", size=15, color=s.text2, lh=20), gap(24),
              inp("E-mail", True), gap(12), inp("Mot de passe"), gap(16),
              h([st("Continuer", size=17, weight=600, color=s.card, lh=22)], h=52, w=w, fill="#3A3A3C", radius=14,
                align="center", justify="center")], w=PW, align="center")
    bar = qbar([("compta@exemple.fr", "stripe.com — Chjave")])
    tap(bar["children"][0], 288, 20)
    return phone(page([body], bottom=keyboard("email", bar=bar), safe=False, fill=s.bg), home_fg=s.ink)


def s_af_save():
    content = v([
        v([h([mark(16), L("chjave · enregistrer", color=C.ink), L("linear.app"), grow(), textlink("Annuler")], h=48, w=PW,
             pad=[0, 12, 0, 20], gap=10, align="center"), hr(C.ink)], w=PW),
        form([
            t("Garder ce nouveau compte ?", size=24, weight=500, lh=30, ls="-1%"),
            path_fields("mindlet", "linear"),
            ifield("identifiant", "contact@exemple.fr"),
            ifield("mot de passe", "x", secret=True, trailing=icon_btn("eye")),
            ifield("adresse", "linear.app", help_="Reprise du site. Chjave le proposera ici la prochaine fois."),
            gap(2),
            ibtn("Enregistrer dans mindlet/linear", "accent"),
        ]),
    ], w=PW)
    base = safari(web_simple("Create your account", [("Email", "contact@exemple.fr", False), ("Password", "••••••••••••", False)],
                             "Sign up"), url="linear.app")
    return phone(base, overlays=[sys_sheet(content)], home_fg=C.ink)


def who_draws():
    """Qui dessine quoi, et ce qu'iOS ne permet pas : la carte à lire avant la bande."""
    def line(what, who, how, ours=False):
        return v([h([h([tag11("nous", solid=True) if ours else tag11(who, color=SYS)], w=64),
                     v([t(what, size=15, weight=600, lh=21), t(fr(how), size=13.5, color=C.text2, lh=19, grow=True)], gap=2,
                       w="fill")], gap=12, w="fill", pad=[12, 0, 12, 0], align="min"), hr()], w="fill")
    a = v([lab("qui dessine quoi", color=C.ink, size=11), gap(10), hr(C.ink),
           line("La proposition au-dessus du clavier", "ios",
                "iOS la compose à partir des identités que nous lui confions (site, identifiant, rien de secret : "
                "ASCredentialIdentityStore). Texte, place et forme ne sont pas à nous."),
           line("Face ID", "ios", "L'animation est celle d'iOS. Nous décidons seulement quand la demander."),
           line("Le clavier, la clé « Mots de passe »", "ios", "Tels quels. La clé ouvre la liste du fournisseur."),
           line("La liste des comptes, la recherche", "nous", "Notre extension, notre DA, dans une feuille qu'iOS présente "
                "(ASCredentialProviderViewController).", ours=True),
           line("La fiche « garder ce compte »", "nous", "Depuis iOS 26.2 seulement. iOS décide du moment, nous dessinons la fiche.",
                ours=True),
           line("La page web, l'app tierce", "tiers", "Ni à nous ni à iOS : dessinées ici en fil de fer gris.")], w=420)
    def no(text):
        return h([icon("x", size=16, color=C.danger), t(fr(text), size=13.5, color=C.ink, lh=19, grow=True)], gap=10, w="fill",
                 align="min")
    b = v([lab("ce qu'ios ne permet pas", color=C.ink, size=11), hr(C.ink), gap(4),
           no("Remplir sans que tu touches la proposition : pas de remplissage silencieux au chargement d'une page."),
           no("Changer le texte, l'ordre ou l'aspect de la barre de suggestions. Y montrer le code 2FA lui-même : "
              "l'identité ne porte qu'un libellé (à vérifier sur appareil)."),
           no("Proposer d'enregistrer un nouveau mot de passe avant iOS 26.2. À partir de 26.2, c'est possible "
              "(SupportsSavePasswordCredentials)."),
           no("Remplir un champ qu'iOS ne reconnaît pas comme identifiant, mot de passe ou code. Recours : appui long sur le "
              "champ, « Remplissage auto », puis Chjave (insertion de texte, iOS 18)."),
           no("Être sûr du site pour un code 2FA : des développeurs signalent des identifiants de service vides sur iOS 18 "
              "(à vérifier). D'où la recherche, toujours présente."),
           gap(6), lab("vérifié le 4 décembre 2026", color=C.text2, size=11),
           t("developer.apple.com (AuthenticationServices), support.apple.com (guide de l'iPhone), "
             "support.1password.com, bitwarden.com.", size=13, color=C.text2, lh=18, grow=True)], gap=10, w=400)
    return h([a, b], gap=40, pad=28, fill=LIGHT.bg, stroke=LIGHT.ink, align="min", name="qui dessine quoi")


def sec_autofill():
    row1 = strip([
        scr("14 Toucher le champ", s_af_1(),
            "Mehdi ouvre github.com dans Safari et touche le champ de l'identifiant. Il n'ouvre pas Chjave, il ne copie rien.",
            sys="Safari et la page web : rien n'est à nous sur cet écran."),
        scr("15 La proposition", s_af_2(),
            "Le clavier monte avec, au-dessus des touches, le compte qui correspond au site : « contact@exemple.fr », et le nom de l'app qui le fournit. "
            "Un toucher suffit. La clé, à droite, ouvre la liste complète.",
            sys="Barre de suggestions dessinée par iOS. Le libellé exact de la seconde ligne est à vérifier sur appareil."),
        scr("16 Face ID", s_af_2(island="faceid", with_tap=False),
            "Chjave doit déchiffrer l'entrée : il demande Face ID. Aucun écran à nous n'apparaît si tout se passe bien. "
            "Si Face ID échoue, notre feuille s'ouvre et demande la passphrase.",
            sys="Animation Face ID d'iOS. À vérifier : si Face ID peut passer sans que notre vue soit présentée "
                "(provideCredentialWithoutUserInteraction), ou si iOS montre brièvement notre feuille (prepareInterfaceToProvideCredential)."),
        scr("17 Rempli", s_af_4(),
            "Les deux champs sont remplis d'un coup, le clavier se retire. Il reste à toucher « Sign in ». Rien n'est passé par le presse-papiers : "
            "le défaut n° 2 ne se pose même pas.",
            sys="La teinte des champs remplis est celle de Safari."),
    ], arrows=True)
    legend = v([lab("à lire d'abord", color=LIGHT.ink, size=11), who_draws()], gap=14)
    row2 = strip([
        scr("18 Plusieurs comptes pour ce site", s_af_multi(),
            "Deux comptes GitHub : la clé de la barre ouvre notre liste. Les comptes du site d'abord, le dernier utilisé en violet, puis tout le coffre. "
            "Toucher une ligne remplit. La recherche est la même que dans l'app.",
            sys="Le cadre de la feuille (coins arrondis, poignée) est à iOS ; le contenu est notre extension. "
                "À vérifier : si iOS affiche les deux comptes côte à côte dans la barre avant qu'on ouvre la liste."),
        scr("19 Aucun compte trouvé", s_af_none(),
            "Le site n'a pas d'entrée à son adresse : la barre ne montre que la clé. Elle ouvre Chjave, qui dit pourquoi et laisse chercher par le nom. "
            "La case retient l'adresse dans l'entrée : la prochaine fois, la proposition viendra toute seule.",
            sys="Avec plusieurs gestionnaires activés, iOS intercale sa propre feuille pour choisir lequel ouvrir (à vérifier sur appareil)."),
        scr("20 Le code à 6 chiffres", s_af_otp(),
            "Le site demande le code 2FA. Chjave le propose au même endroit : on ne quitte pas la page, on ne retient pas six chiffres. "
            "Un compte = une entrée : le code vient de la même entrée que le mot de passe.",
            sys="Possible depuis iOS 18 (ProvidesOneTimeCodes). iOS choisit le clavier numérique et dessine la proposition ; son libellé exact est à vérifier."),
        scr("21 Dans une app", s_af_app(),
            "Même geste dans une app : la proposition arrive si l'app a déclaré son site (domaines associés). Sinon, la clé ouvre la recherche, comme en 19.",
            sys="L'écran de l'app n'est pas à nous. La barre et le clavier sont à iOS."),
        scr("22 Garder un nouveau compte", s_af_save(),
            "Après une inscription, iOS propose d'enregistrer le compte et nous passe la main : notre fiche arrive remplie, il reste à choisir le dossier. "
            "Sans cela, on crée l'entrée dans l'app (écran 09).",
            sys="iOS 26.2 ou plus récent (SupportsSavePasswordCredentials, ASSavePasswordRequest). Le moment où iOS déclenche la demande et ce qu'il affiche avant sont à vérifier sur appareil.",
            tags=("ensuite", "à vérifier")),
    ])
    return section(
        "4 · Remplissage automatique",
        "Le parcours le plus important : se connecter sans ouvrir Chjave. En haut, la bande pas à pas dans Safari. En bas, les cas : plusieurs comptes, aucun compte, le code 2FA, une app, un nouveau compte.",
        [v([h([row1, legend], gap=72, align="min"), row2], gap=72)])


# ================================================================ 5. Arriver
def ob(step, title, text, kids, primary=None, secondary=None, total=4, pico=None):
    """Une étape du premier lancement : où on en est, un titre, une phrase, une action."""
    head = h([mark(16), L(f"étape {step} sur {total}" if step else "c'est prêt", color=C.ink), grow(),
              h([rect(28, 4, fill=C.ink if i < (step or total) else C.line) for i in range(total)], gap=4)], h=52, w=PW,
             pad=[0, 20, 0, 20], gap=10, align="center")
    body = v([t(title, size=30, weight=500, lh=36, ls="-1.5%", grow=True), t(text, size=17, color=C.text2, lh=25, grow=True),
              gap(4), kids], pad=[20, 20, 0, 20], gap=12, w=PW)
    foot = v([primary and ibtn(primary, "accent", ico=pico),
              secondary and h([textlink(secondary)], w="fill", justify="center")], gap=4, pad=[0, 20, 8, 20], w=PW)
    return phone(page([head, hr(C.ink), body], bottom=foot))


def keyblock(label, value, action=None):
    return v([L(label), h([mono(value, size=15, lh=22, grow=True), action], w="fill", h=52, pad=[0, 4 if action else 14, 0, 14],
                          gap=8, align="center", fill=C.surface, stroke=C.line)], gap=6, w="fill")


def s_ob_repo():
    return ob(1, "Où est ton coffre ?",
              "Chjave lit le même dépôt Git que ton Mac. Rien d'autre à installer, aucun compte à créer.",
              [keyblock("adresse du dépôt", "git@github.com:exemple/coffre.git"),
               keyblock("clé ssh de cet iphone", "ssh-ed25519 AAAAC3Nz…Qk7p", icon_btn("copy")),
               t("Créée ici, elle ne quitte pas l'iPhone. Ajoute sa partie publique chez ton hébergeur Git, "
                 "avec le droit d'écrire.", size=16, color=C.text2, lh=23, grow=True)],
              primary="Récupérer le dépôt", secondary="Scanner le QR code affiché par le Mac", pico="import")


def choice(ic, title, sub, on=False):
    fg, fg2 = (C.on_accent, C.on_accent) if on else (C.ink, C.text2)
    return h([icon(ic, size=24, color=fg), v([t(title, size=17, weight=600, lh=24, color=fg),
                                             t(sub, size=16, lh=22, color=fg2, grow=True)], gap=2, w="fill"),
              icon("right", size=20, color=fg)], w="fill", pad=[16, 14, 16, 16], gap=14, align="center",
             fill=C.accent if on else None, stroke=C.ink)


def s_ob_key():
    return ob(2, "Apporte ta clé privée.",
              "Sans elle, les entrées restent illisibles. Elle voyage telle qu'elle est sur ton Mac : chiffrée par sa passphrase.",
              [choice("qr", "Scanner le QR code du Mac", "Sur le Mac : Chjave, Clés, « Envoyer vers un iPhone ».", on=True),
               choice("import", "Importer un fichier", "Une clé exportée (.asc), reçue par AirDrop ou dans Fichiers."),
               gap(2),
               banner_i("La passphrase n'est ni dans le QR code ni dans le fichier. Sans elle, la clé ne sert à rien. "
                        "Chjave n'envoie ta clé nulle part : ni serveur, ni iCloud.")])


def s_ob_faceid():
    return ob(3, "Ouvre avec Face ID.",
              "Tape ta passphrase une seule fois. L'iPhone la garde dans son trousseau, et seul ton visage la libère.",
              [ifield("passphrase de la clé", "x", secret=True, focus=True, trailing=icon_btn("eye")),
               h([avatar("MG", 24, solid=True), L("clé A828 3691 723D CDD4 · reconnue", color=C.ink)], gap=10, align="center"),
               gap(2),
               v([h([v([t("Déverrouiller avec Face ID", size=17, lh=24, grow=True),
                        t("Sinon, la passphrase à chaque fois.", size=16, color=C.text2, lh=22, grow=True)], gap=2, w="fill"),
                     itoggle(True)], w="fill", pad=[14, 0, 14, 0], gap=12, align="center", stroke=C.line, sides=(1, 0, 1, 0))],
                 w="fill")],
              primary="Activer Face ID", secondary="Plus tard", pico="faceid")


def step_line(n, text, last=False):
    return h([mono(n, size=14, lh=24, weight=500, color=C.text2), t(text, size=17, lh=24, grow=True)], gap=14, w="fill",
             pad=[12, 0, 12, 0], align="min", stroke=C.line, sides=(0, 0, 0 if last else 1, 0))


def s_ob_autofill():
    return ob(4, "Remplis partout.",
              "Pour proposer tes comptes dans Safari et dans les apps, iOS veut ton accord. C'est un réglage du système : "
              "Chjave ne peut pas le changer à ta place.",
              [h([rect(8, 8, stroke=C.ink), L("pas encore activé", color=C.ink)], gap=8, align="center"),
               v([hr(C.ink),
                  step_line("01", "Réglages, Général, « Remplissage automatique et mots de passe »."),
                  step_line("02", "Active « Remplir automatiquement les mots de passe et les clés d'accès »."),
                  step_line("03", "Dans la liste des apps, active Chjave.", last=True),
                  hr(C.ink)], w="fill")],
              primary="Activer le remplissage automatique", secondary="Plus tard", pico="ext")


def done_line(text, sub, ok=True):
    return h([h([icon("check" if ok else "info", size=16, color=C.on_inv if ok else C.ink, weight=2 if ok else 1.5)], w=24, h=24,
                fill=C.inv if ok else None, stroke=C.ink, align="center", justify="center"),
              v([t(text, size=17, weight=500, lh=24, grow=True), t(sub, size=16, color=C.text2, lh=22, grow=True)], gap=2, w="fill")],
             gap=14, w="fill", pad=[12, 0, 12, 0], align="min", stroke=C.line, sides=(0, 0, 1, 0))


def s_ob_done():
    return ob(0, "Tout est là.",
              "Le même coffre que sur ton Mac, à jour, lisible même sans réseau.",
              [v([hr(C.ink),
                  done_line("Dépôt récupéré", "23 entrées, 4 dossiers."),
                  done_line("Clé A828 3691 723D CDD4", "Importée, protégée par sa passphrase."),
                  done_line("Face ID", "Ouvre le coffre et autorise chaque remplissage."),
                  done_line("Remplissage automatique", "Chjave est activé dans les réglages d'iOS."),
                  done_line("Ta clé vit à deux endroits", "Ce Mac et cet iPhone. Garde quand même une "
                            "sauvegarde hors ligne.", ok=False)], w="fill")],
              primary="Ouvrir le coffre")


def sec_arrive():
    return section(
        "5 · Arriver",
        "Premier lancement, quatre étapes. Chacune dit ce qu'elle fait, pourquoi, et ce qui ne quitte jamais l'iPhone.",
        [strip([
            scr("23 Étape 1 · le dépôt", s_ob_repo(),
                "On colle l'adresse du dépôt, ou on scanne le QR code que l'app Mac affiche (il porte la même adresse). "
                "L'iPhone crée sa propre clé SSH : on peut la révoquer seule s'il est perdu. Le filet du haut montre l'avancée."),
            scr("24 Étape 2 · la clé privée", s_ob_key(),
                "Deux chemins : le QR code affiché par le Mac (le plus court, en violet) ou un fichier. Le bandeau dit l'essentiel : "
                "la clé reste protégée par sa passphrase, et ne passe par aucun serveur.",
                sys="À vérifier avec la clé de Mehdi : une clé ed25519 tient dans un QR code ; une clé RSA 4096 demandera plusieurs QR codes à la suite, ou le fichier."),
            scr("25 Étape 3 · Face ID", s_ob_faceid(),
                "La passphrase se tape une fois. Elle est rangée dans le trousseau de l'iPhone, verrouillée par Face ID : "
                "c'est ce qui permet de remplir un mot de passe en un regard. Refuser reste possible.",
                sys="La demande « Autoriser Chjave à utiliser Face ID » est une alerte d'iOS, affichée une seule fois."),
            scr("26 Étape 4 · remplissage automatique", s_ob_autofill(),
                "Le bouton demande l'activation ; si iOS refuse ou si la version est plus ancienne, il ouvre la bonne page des Réglages. "
                "Le chemin est écrit en toutes lettres pour qui veut le faire à la main. L'état est affiché, pas supposé.",
                sys="iOS 18 et plus : l'app peut demander l'activation, iOS montre sa propre alerte (ASSettingsHelper.requestToTurnOnCredentialProviderExtension). "
                    "iOS 17 : le bouton ouvre la page des Réglages. Jusqu'à trois apps peuvent être activées."),
            scr("27 Prêt", s_ob_done(),
                "Un récapitulatif de ce qui vient d'être fait, avec ses chiffres. La dernière ligne répond au défaut n° 6 : "
                "la clé n'existe plus à un seul endroit, et l'app le dit sans en faire une alarme."),
        ])])


# ================================================================ 6. Synchroniser et partager
def home_with(state, extra, n=7, lead=None, offline=False):
    hh = BODY - 52 - 1 - 56 - 1 - 59
    lst = v([extra, listhead("récents d'abord", f"{TOTAL} entrées"), lead, rows(ENTRIES[:n])], w=PW, h=hh, clip=True)
    return phone(page([topbar(state), searchbar(), lst], bottom=tabbar(0), safe=False), offline=offline)


def s_pull():
    pull = v([h([icon("sync", size=20), v([t("Relâche pour synchroniser", size=17, weight=500, lh=24),
                                          L("3 à envoyer · 1 à recevoir")], gap=2)], h=84, w=PW,
                pad=[0, 20, 0, 20], gap=14, align="center", fill=C.surface), hr()], w=PW)
    tap(pull["children"][0], PW - 56, 42)
    return home_with("push", pull)


def s_offline():
    ban = v([h([icon("wifioff", size=20), t("Hors ligne. Tout reste lisible et modifiable. Tes 3 changements partiront "
                                            "au retour du réseau.", size=16, lh=22, grow=True)], w=PW,
               pad=[12, 20, 12, 20], gap=12, align="min", fill=C.surface, stroke=C.ink, sides=(0, 0, 0, 4)), hr()], w=PW)
    return home_with("off", ban, offline=True)


def version_card(who, initials, when, changes, on=False):
    radio = h([on and rect(10, 10, fill=C.ink)], w=22, h=22, stroke=C.ink, align="center", justify="center")
    head = h([radio, avatar(initials, 24, solid=on), t(who, size=17, weight=600, lh=24), grow(), L(when)], gap=10, w="fill",
             align="center")
    lines = [h([L(k, w=96), t(val, size=16, lh=22, color=C.ink if changed else C.text2, weight=500 if changed else 400),
                grow(), changed and L("modifié", color=C.ink), changed and rect(8, 8, fill=C.ink)],
               gap=8, w="fill", h=24, align="center")
             for k, val, changed in changes]
    return v([head, hr(), lines], gap=10, pad=14, w="fill", stroke=C.ink, sw=2 if on else 1, fill=C.surface if on else None)


def s_conflict():
    body = v([L("conflit", color=C.danger),
              t("Deux versions de stripe.", size=24, weight=500, lh=30, ls="-1%", grow=True),
              t("Anthony et toi l'avez modifiée avant de synchroniser. Rien n'est perdu : choisis celle qui reste.",
                size=16, color=C.text2, lh=23, grow=True),
              version_card("La tienne", "MG", "auj. 9:12", [("mot de passe", "••••••••••••", True),
                                                             ("identifiant", "compta@exemple.fr", False)], on=True),
              version_card("Celle d'Anthony", "AM", "hier 18:40", [("mot de passe", "••••••••••••", False),
                                                                    ("identifiant", "factu@exemple.fr", True)])],
             pad=[16, 20, 0, 20], gap=12, w=PW)
    foot = v([hr(C.ink), v([ibtn("Garder la mienne", "accent"),
                            h([textlink("Garder les deux : stripe et stripe-2")], w="fill", justify="center")], gap=2,
                           pad=[12, 16, 4, 16], w=PW)], w=PW)
    return phone(page([navbar("stripe", crumb="mindlet", right=sync_state("conflict")), body], bottom=foot))


def person(initials, name, key_, you=False):
    return h([avatar(initials, 32, solid=you), v([h([t(name, size=17, weight=500, lh=24), you and tag11("toi")], gap=8,
                                                    align="center"), L(key_)], gap=2)], gap=14, h=68, w=PW,
             pad=[0, 20, 0, 20], align="center", stroke=C.line, sides=(0, 0, 1, 0))


def s_shared():
    mind = [e for e in ENTRIES if e[0] == "mindlet"] + [("mindlet", "cloudflare", "dev@exemple.fr", "", True, "")]
    lst = v([listhead("qui peut déchiffrer", "2 clés"),
             person("MG", PEOPLE[0][1], PEOPLE[0][2], you=True), person("AM", PEOPLE[1][1], PEOPLE[1][2]),
             h([t("Chaque entrée du dossier est chiffrée pour ces deux clés. Ajouter ou retirer quelqu'un se fait sur le Mac : "
                  "il faut tout rechiffrer.", size=16, color=C.text2, lh=23, grow=True)], pad=[14, 20, 14, 20], w=PW),
             listhead("dans ce dossier", "9 entrées"), rows(mind)], w=PW, h=BODY - 53, clip=True)
    return phone(page([navbar("mindlet", crumb="dossiers", right=h([tag11("partagé", color=C.ink), gap(8)])), lst]))


def sec_sync():
    return section(
        "6 · Synchroniser et partager",
        "pass enregistre mais n'envoie pas (défaut n° 4). Ici la synchro est automatique, et son état se lit toujours au même endroit : en haut à droite.",
        [strip([
            scr("28 Tirer pour synchroniser", s_pull(),
                "La synchro part seule à l'ouverture et après chaque changement. Tirer la liste la force. L'en-tête dit « 3 à envoyer » "
                "tant que ce n'est pas parti : le carré est vide, il se remplira."),
            scr("29 Hors ligne", s_offline(),
                "Sans réseau, rien ne se bloque : le dépôt est sur l'iPhone, tout se lit, se copie, se modifie. "
                "Le bandeau dit ce qui attend et quand ça partira. Aucune action n'est demandée."),
            scr("30 Conflit", s_conflict(),
                "Deux personnes ont modifié la même entrée. Chjave montre qui, quand, et quel champ a changé, sans jamais afficher le secret. "
                "Un choix est déjà fait (la tienne), l'autre est à un toucher, et « garder les deux » ne perd rien."),
            scr("31 Dossier partagé", s_shared(),
                "Le dossier dit pour qui il est chiffré, avec l'empreinte de chaque clé : on vérifie d'un coup d'œil que seul l'associé peut lire. "
                "Gérer les personnes reste sur le Mac, où le rechiffrement est possible."),
        ])])


# ================================================================ 7. Réglages
def srow(label, value=None, trailing=None, sub=None, danger=False, mono_=False, last=False):
    left = v([t(label, size=17, lh=24, color=C.danger if danger else None),
              sub and t(sub, size=16, color=C.text2, lh=22, grow=True)], gap=1, w="fill")
    val = value and (mono(value, size=14, lh=22, color=C.text2) if mono_ else t(value, size=17, color=C.text2, lh=24))
    return h([left, val, trailing], w=PW, pad=[13, 14 if trailing is not None and trailing.get("name", "").startswith("bouton")
                                               else 20, 13, 20], gap=10, align="center", stroke=C.line,
             sides=(0, 0, 0 if last else 1, 0))


def chev():
    return icon("right", size=20, color=C.text2)


def settings_title():
    return v([h([t("Réglages", size=17, weight=600, lh=24), grow(), sync_state("ok")], h=52, w=PW, pad=[0, 20, 0, 20],
                align="center"), hr(C.ink)], w=PW)


def s_settings_1():
    body = v([
        listhead("sécurité"),
        srow("Déverrouiller avec Face ID", trailing=itoggle(True)),
        srow("Verrouillage automatique", "Dès la sortie", chev()),
        srow("Effacer le presse-papiers", "45 s", chev()),
        srow("Demander Face ID pour remplir", trailing=itoggle(True), last=True),
        listhead("remplissage automatique"),
        srow("Chjave dans Safari et les apps", trailing=h([L("activé", color=C.ink), rect(8, 8, fill=C.ink)], gap=8, align="center")),
        srow("Proposer aussi les codes 2FA", trailing=itoggle(True)),
        srow("Ouvrir les réglages d'iOS", trailing=icon("ext", size=20, color=C.text2), last=True),
        listhead("synchronisation"),
        srow("Dépôt", "…exemple/coffre.git", chev(), mono_=True),
        srow("Synchroniser automatiquement", trailing=itoggle(True)),
        srow("Dernier échange", "il y a 2 min", last=True),
    ], w=PW, h=BODY - 53 - 59, clip=True)
    return phone(page([settings_title(), body], bottom=tabbar(2), safe=False))


def s_settings_2():
    body = v([
        listhead("clés"),
        srow("Ta clé", "A828 3691 723D CDD4", chev(), mono_=True),
        srow("Sauvegarde hors ligne", "2 juin 2026", chev(), sub="Il y a 6 mois. Vérifie qu'elle se lit encore."),
        srow("Envoyer la clé vers un autre appareil", trailing=chev()),
        srow("Clé SSH de cet iPhone", "ed25519 …Qk7p", icon("copy", size=20, color=C.text2), mono_=True, last=True),
        listhead("à propos"),
        srow("Version", "0.1 (12)"),
        srow("Code source et licence", "open source", chev()),
        srow("Composants libres utilisés", trailing=chev(), last=True),
        listhead("cet iphone"),
        srow("Effacer le coffre de cet iPhone", danger=True, sub="Le dépôt et ton Mac ne sont pas touchés.", last=True),
    ], w=PW, h=BODY - 53 - 59, clip=True)
    return phone(page([settings_title(), body], bottom=tabbar(2), safe=False))


def sec_settings():
    return section(
        "7 · Réglages",
        "Peu de réglages, chacun avec sa valeur visible. Cinq groupes : sécurité, remplissage automatique, synchronisation, clés, à propos.",
        [strip([
            scr("32 Réglages · haut de page", s_settings_1(),
                "Chaque ligne montre sa valeur : pas besoin d'entrer pour savoir. Le remplissage automatique affiche son état réel, lu auprès d'iOS, "
                "et un raccourci vers la bonne page des Réglages. Les interrupteurs sont en encre : le violet reste à l'onglet, « tu es ici ».",
                sys="L'état « activé » vient d'iOS (ASCredentialIdentityStore.getState). L'activer ou le couper se fait dans Réglages, pas ici."),
            scr("33 Réglages · suite", s_settings_2(),
                "Les clés : l'empreinte, la date de la dernière sauvegarde et un rappel quand elle vieillit (défaut n° 6). "
                "À propos : version, code source, licence. Tout en bas, la seule action irréversible, en brique, avec ce qu'elle ne touche pas."),
        ])])


# ================================================================ 8. Sombre et états limites
def dark(fn):
    with theme(DARK):
        return fn()


def s_empty():
    body = v([gap(72), h([h([icon("key", size=24, color=C.text2)], w=56, h=56, stroke=C.text2, dash=[4, 4], align="center", justify="center")], w=PW - 40), gap(28), L("coffre vide"),
              gap(8), t("Aucune entrée pour l'instant.", size=24, weight=500, lh=30, ls="-1%", grow=True), gap(8),
              t("Crée la première ici, ou ajoute-la sur ton Mac : elle arrivera à la prochaine synchro.", size=17,
                color=C.text2, lh=25, grow=True), gap(24), ibtn("Nouvelle entrée", "accent", ico="plus")], pad=[0, 20, 0, 20],
             w=PW)
    return phone(page([topbar("ok"), searchbar(), body], bottom=tabbar(0), safe=False))


def s_decrypt_error():
    body = v([L("déchiffrement impossible", color=C.danger),
              t("Cette entrée n'est pas chiffrée pour ta clé.", size=24, weight=500, lh=30, ls="-1%", grow=True),
              t("mindlet/ovh a été enregistrée pour la clé d'Anthony seulement. La tienne n'est pas dans la liste : "
                "personne d'autre que lui ne peut la lire.", size=16, color=C.text2, lh=23, grow=True),
              v([hr(C.ink),
                 h([L("chiffrée pour", w=118), avatar("AM", 24), mono("51C0 77E2 9B4F 1A6D", size=14, lh=22)], gap=10, w="fill",
                   pad=[12, 0, 12, 0], align="center"), hr(),
                 h([L("ta clé", w=118), avatar("MG", 24, solid=True), mono("A828 3691 723D CDD4", size=14, lh=22)], gap=10,
                   w="fill", pad=[12, 0, 12, 0], align="center"), hr(C.ink)], w="fill"),
              banner_i("Quoi faire : demande à Anthony de rechiffrer le dossier mindlet sur son Mac, puis synchronise.")],
             pad=[16, 20, 0, 20], gap=12, w=PW)
    foot = v([hr(C.ink), v([ibtn("Prévenir Anthony", "primary"),
                            h([textlink("Voir le détail technique")], w="fill", justify="center")], gap=2,
                           pad=[12, 16, 4, 16], w=PW)], w=PW)
    return phone(page([navbar("ovh", crumb="mindlet"), body], bottom=foot))


def sec_dark():
    return section(
        "8 · Sombre et états limites",
        "Le thème Nuit suit le réglage d'iOS. Et deux moments où rien ne va comme prévu : un coffre vide, une entrée qu'on ne peut pas ouvrir.",
        [strip([
            scr("34 Accueil · sombre", dark(s_home),
                "Même écran, thème Nuit. Le violet garde son rôle (l'onglet où l'on est) et son contraste. Les filets passent en gris sombre, le texte en lait.",
                tags=("sombre",)),
            scr("35 Détail · sombre", dark(s_detail),
                "Le code 2FA reste lisible de loin. Le bouton violet est le seul aplat vif de l'écran, comme en clair.",
                tags=("sombre",)),
            scr("36 Coffre vide", s_empty(),
                "Après un premier lancement sur un dépôt neuf. L'écran dit pourquoi il est vide et propose les deux façons de le remplir. "
                "La recherche et les onglets sont déjà là : on voit l'app telle qu'elle sera."),
            scr("37 Erreur de déchiffrement", s_decrypt_error(),
                "Pas de « erreur inconnue » (défaut n° 5). L'écran dit ce qui s'est passé, montre les deux empreintes pour le prouver, "
                "et dit quoi faire. Le bouton prépare un message pour Anthony ; le détail brut de GnuPG reste à un toucher.",
                sys="« Prévenir Anthony » ouvre la feuille de partage d'iOS avec un message prêt : c'est toi qui l'envoies."),
        ])])


SECTIONS = [sec_open, sec_entry, sec_write, sec_autofill, sec_arrive, sec_sync, sec_settings, sec_dark]


def make():
    with theme(LIGHT):
        secs = [f() for f in SECTIONS]
    return board("04-ios", "L'iPhone, et le remplissage automatique.",
                 "Le même coffre en poche. Tout ce que l'app dessine suit notre DA ; tout ce qu'iOS dessine (clavier, barre de "
                 "suggestions, Face ID, feuilles système) est montré tel quel, en gris neutre et arrondi, avec l'étiquette SYSTÈME. "
                 "Le disque gris marque l'endroit où le doigt touche.",
                 secs, w=3400)


if __name__ == "__main__":
    build(make(), only=sys.argv[1] if len(sys.argv) > 1 else None)
