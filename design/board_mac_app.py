"""Planche 02 : l'application macOS en fenêtre. Là où l'on gère le coffre.

La fenêtre flottante (planche 01) sert à trouver et copier. Celle-ci sert à ranger, modifier, partager,
remonter l'historique, vérifier la santé et régler. Trois colonnes séparées par des filets :
barre latérale, liste, détail.

    python3 board_mac_app.py            toute la planche
    python3 board_mac_app.py partage    les sections dont le titre contient « partage »
    python3 board_mac_app.py --ecran 07 un seul écran, pour relire de près (écrit dans $CHJAVE_TMP ou /tmp)
"""
import os
import sys

import kit as _kit
from kit import *

# ================================================================ mesures
W, H = 1180, 760          # la fenêtre principale
BAR = 39                  # barre de titre (38) + filet (1), dessinés par macOS
CH = H - BAR              # hauteur utile
SB, LW = 216, 320         # barre latérale, liste
DW = W - SB - LW          # détail
FOOT = 36                 # pied : ce que fait le clavier, là, maintenant
BODY = CH - FOOT

SCREENS = []              # (titre, nœud) : pour --ecran


def scr(title, node, note, w=W, tags=(), sys_=None):
    s = screen(title, node, note=note, w=w, tags=tags, sys=sys_)
    SCREENS.append((title, s))
    return s


# ================================================================ données (celles du kit, complétées pour remplir les dossiers)
class E:
    def __init__(self, folder, name, user, url, otp, last):
        self.folder, self.name, self.user, self.url, self.otp, self.last = folder, name, user, url, otp, last
        self.path = f"{folder}/{name}"


_EXTRA = [
    ("mindlet", "cloudflare", "contact@exemple.fr", "dash.cloudflare.com", True, "25 nov."),
    ("mindlet", "figma", "design@exemple.fr", "figma.com", False, "21 nov."),
    ("mindlet", "linear", "contact@exemple.fr", "linear.app", False, "14 nov."),
    ("mindlet", "scaleway", "mindlet-admin", "console.scaleway.com", True, "9 nov."),
    ("clients", "atelier-wordpress", "admin", "atelier.exemple/wp-admin", False, "30 oct."),
    ("clients", "boulangerie-ovh", "bl-admin", "ovh.com", True, "18 oct."),
    ("clients", "cave-shopify", "contact@exemple.fr", "admin.shopify.com", True, "6 oct."),
    ("clients", "garage-google", "garage@exemple.fr", "accounts.google.com", False, "1 oct."),
    ("banque", "paypal", "compta@exemple.fr", "paypal.com", True, "15 nov."),
    ("banque", "wise", "compta@exemple.fr", "wise.com", False, "2 nov."),
    ("perso", "ameli", "1234567890123", "ameli.fr", False, "7 nov."),
    ("perso", "free-mobile", "12345678", "mobile.free.fr", False, "29 oct."),
    ("perso", "sncf", "mehdi@exemple.fr", "sncf-connect.com", False, "11 oct."),
]
ALL = [E(*e) for e in ENTRIES] + [E(*e) for e in _EXTRA]
BY = {e.path: e for e in ALL}
N_2FA = sum(1 for e in ALL if e.otp)          # 9
SHARED = {f: s for f, _, s in FOLDERS}


def in_folder(f):
    return sorted((e for e in ALL if e.folder == f), key=lambda e: e.name)


# ================================================================ petites briques propres à cette planche
def act(label, k, ico=None, color=None):
    """Une action de ligne : (icône) LIBELLÉ [touche]."""
    return h([ico and icon(ico, color=color or C.text2), lab(label, color=color), key(k, color=color)], gap=6, align="center")


def people_mark(n=2, color=None):
    """Marque « partagé » : une silhouette et le nombre de personnes qui peuvent déchiffrer."""
    return h([icon("user", size=12, color=color or C.text2, weight=1.25), mono(str(n), size=11, color=color or C.text2, lh=14)],
             gap=2, align="center", name="partagé")


def dot(kind="ok", size=8):
    """Le point d'état de la synchro. Plein encre : à jour. Creux : en attente. Signal : hors ligne. Brique : conflit."""
    if kind == "ahead":
        return rect(size, size, stroke=C.ink)
    return rect(size, size, fill={"ok": C.ink, "offline": C.warn, "conflict": C.danger}[kind])


def absolute(w, h_, kids, name="calque", clip=True):
    """Cadre sans mise en page : les enfants portent x et y. Sert seulement à poser une feuille sur une fenêtre."""
    return {"type": "frame", "width": w, "height": h_, "name": name,
            "props": {"fill": "none", "stroke": "none", "clip": clip}, "children": kids}


def at(node, x, y):
    node["x"], node["y"] = x, y
    return node


def over(base, sheet, sw, y=56, w=W, h_=CH, scrim="47"):
    """Pose une feuille modale sur le contenu d'une fenêtre : le fond s'assombrit, la feuille est centrée."""
    veil = at(rect(w, h_, fill="#0B0C0F" + scrim), 0, 0)
    return absolute(w, h_, [at(base, 0, 0), veil, at(sheet, (w - sw) // 2, y)])


def sheet(kicker, title, body, buttons, w=640, info=None, pad=24):
    """Une feuille : ce que nous dessinons quand une décision bloque la fenêtre. Angles droits, filet encre."""
    head = v([lab(kicker), t(title, size=19, weight=600, lh=26, grow=True)], gap=4, pad=[20, pad, 18, pad], w="fill")
    foot = h([info, grow(), buttons], gap=10, pad=[12, pad, 12, pad], w="fill", align="center", fill=C.surface)
    return v([head, hr(C.ink), v(body, pad=[20, pad, 22, pad], gap=18, w="fill"), hr(), foot], w=w, fill=C.bg, stroke=C.ink,
             effects=shadow(18, 44, "55"), name=f"feuille/{title}")


def win(content, dark=False, title="Chjave", w=W, h_=H):
    return mac_window(title, content, w=w, h_=h_, dark=dark)


# ================================================================ barre latérale
def side_row(ico, label, right=None, state=None):
    """state : None, "on" (choisi, le clavier est ailleurs) ou "focus" (choisi, le clavier est ici : violet)."""
    fg = C.on_accent if state == "focus" else C.ink
    return h([icon(ico, color=fg if state else C.text2), t(label, size=13, weight=600 if state else 400, color=fg, lh=18), grow(), right],
             gap=10, pad=[0, 12, 0, 13 if state == "on" else 16], h=30, w="fill", align="center",
             fill={"focus": C.accent, "on": C.bg}.get(state), stroke=C.ink if state == "on" else None, sides=(0, 0, 0, 3))


def side_group(label):
    return h([lab(label)], pad=[18, 12, 6, 16], w="fill")


def sync_foot(state="ok", on=False):
    title, sub = {"ok": ("synchronisé", "il y a 2 min"), "ahead": ("3 à envoyer", "dernier envoi hier"),
                  "offline": ("hors ligne", "3 à envoyer"), "conflict": ("1 conflit", "mindlet/ovh")}[state]
    return v([hr(), h([dot(state), v([lab(title, color=C.ink), t(sub, size=12, color=C.text2, lh=16)], gap=1), grow(),
                       key("⌘J", color=C.text2)], gap=10, pad=[10, 12, 12, 13 if on else 16], w="fill", align="center",
                      fill=C.bg if on else None, stroke=C.ink if on else None, sides=(0, 0, 0, 3))], w="fill")


def sidebar(sel="Tout", focus=False, sync="ok", health=6, trash=2, h_=CH, people=None, counts=None):
    """La barre latérale. Les vues portent leur touche, les dossiers leur compteur et la marque « partagé »."""
    people = people or {}
    counts = counts or {}

    def st(name):
        return ("focus" if focus else "on") if sel == name else None

    def fg(name):
        return C.on_accent if (sel == name and focus) else C.text2

    views = [("key", "Tout", "⌘1"), ("star", "Favoris", "⌘2"), ("clock", "Codes 2FA", "⌘3"), ("history", "Récents", "⌘4")]
    rows = [h([mark(12), t("Coffre", size=13, weight=600, lh=18), grow(), act("verrouiller", "⌘L")], gap=8, pad=[0, 12, 0, 16],
              h=48, w="fill", align="center"), hr(), gap(8)]
    rows += [side_row(i, n, key(k, color=fg(n)), st(n)) for i, n, k in views]
    rows.append(side_group("dossiers"))
    for name, count, shared in FOLDERS:
        right = h([shared and people_mark(people.get(name, 2), fg(name)), mono(str(counts.get(name, count)), size=11, color=fg(name), w=18, align="right", lh=14)],
                  gap=8, align="center")
        rows.append(side_row("folder", name, right, st(name)))
    rows.append(side_group("entretien"))
    alert = health and h([t(str(health), size=10, weight=600, fam=MONO, color=LIGHT.ink, lh=14)], pad=[1, 5, 1, 5], fill=C.warn)
    rows.append(side_row("shield", "Santé", alert, st("Santé")))
    rows.append(side_row("trash", "Corbeille", mono(str(trash), size=11, color=fg("Corbeille"), lh=14), st("Corbeille")))
    return v(rows + [vgrow(), sync_foot(sync, on=(sel == "Synchro"))], w=SB, h=h_, fill=C.surface, stroke=C.line, sides=(0, 1, 0, 0), name="barre latérale")


# ================================================================ liste
def list_header(title, count, new=True):
    plus = new and h([icon("plus"), key("⌘N")], gap=6, pad=[4, 6, 4, 6], align="center", stroke=C.ink, name="nouvelle entrée")
    return v([h([t(title, size=15, weight=600, lh=20), lab(count), grow(), plus], gap=10, pad=[0, 12, 0, 16], h=48, w="fill", align="center"),
              hr(),
              h([icon("search", color=C.text2), t("Filtrer", size=13, color=C.text2, lh=18), grow(), key("⌘F", color=C.text2)], gap=8,
                pad=[0, 12, 0, 16], h=36, w="fill", align="center", fill=C.surface), hr()], w="fill")


def group_row(folder, count=None):
    n = count if count is not None else dict((f, c) for f, c, _ in FOLDERS)[folder]
    return v([h([lab(folder, color=C.ink), lab(f"· {n}"), grow(), SHARED.get(folder) and people_mark()], gap=6, pad=[12, 12, 6, 16], w="fill",
                align="center"), hr()], w="fill")


def entry_row(e, sel=False, right=None, with_folder=False, sub=None, struck=False):
    fg = C.on_accent if sel else C.ink
    fg2 = C.on_accent if sel else C.text2
    s = sub or (e.user or "sans identifiant")
    if with_folder and not sub:
        s = f"{e.folder} · {s}"
    if right is None:
        right = e.otp and tag("2fa", color=fg if sel else None)
    return v([h([v([t(e.name, size=14, weight=500, color=fg, lh=20, strike=struck), t(s, size=12, color=fg2, lh=16)], gap=1), grow(), right],
                gap=8, pad=[8, 12, 8, 16], w="fill", align="center", fill=C.accent if sel else None), hr()], w="fill", name=f"ligne/{e.path}")


def list_col(header, rows, h_=BODY, w=LW):
    return v([header] + rows, w=w, h=h_, clip=True, stroke=C.line, sides=(0, 1, 0, 0), name="liste")


def list_all(sel="mindlet/github"):
    rows = []
    for f in ("mindlet", "clients"):
        rows.append(group_row(f))
        rows += [entry_row(e, sel=(e.path == sel)) for e in in_folder(f)]
    return list_col(list_header("Tout", f"{TOTAL} entrées"), rows)


def list_folder(f, sel=None):
    return list_col(list_header(f, f"{len(in_folder(f))} entrées"), [entry_row(e, sel=(e.path == sel)) for e in in_folder(f)])


# ================================================================ détail
NOTES = {
    "mindlet/github": "Compte propriétaire de l'organisation. Les codes de secours sont imprimés, dans le coffre du bureau.",
    "mindlet/ovh": "Identifiant client OVH. Le domaine exemple.fr se renouvelle en mars.",
}
META = {   # (date, auteur, initiales, nombre de versions)
    "mindlet/github": ("12 nov. 2026 à 09:14", "Anthony", "AM", 4),
    "mindlet/ovh": ("aujourd'hui à 11:15", "Anthony", "AM", 3),
}


def field_row(label, value, actions=None, last=False, top=None):
    return v([h([v([top or lab(label), value], gap=5, w="fill"), actions], gap=20, pad=[13, 0, 13, 0], w="fill", align="center"),
              not last and hr()], w="fill")


def detail_head(e, fav=True, actions=None, w=DW):
    if actions is None:
        actions = [btn("Modifier", "secondary", k="⌘E", size="s"), btn("Historique", "ghost", k="⌘Y", size="s")]
    return v([h([v([h([lab(e.folder), lab("/", color=C.text3)], gap=6),
                    h([t(e.name, size=24, weight=600, lh=30, ls="-1%"), icon("star", color=C.ink if fav else C.text3)], gap=10, align="center")],
                   gap=2), grow(), actions], gap=8, pad=[18, 24, 16, 28], w="fill", align="max"), hr(C.ink)], w=w)


def secret_dots(n=20, color=None):
    return t("•" * n, size=18, lh=22, ls="14%", color=color)


def otp_block(code=EXAMPLE_OTP, left=18, frac=0.6):
    """Le code en grand : c'est le seul champ qu'on lit et recopie à la main."""
    top = h([lab("code 2fa"), grow(), lab(f"change dans {left} s")], w="fill", align="center")
    return v([h([v([top, otp_code(code), gap(2), progress(frac, w="fill")], gap=4, w="fill"), act("copier", "⌘↵", "copy")], gap=20, w="fill",
                align="center", pad=[14, 0, 16, 0]), hr()], w="fill")


def meta_block(e):
    date, who, ini, n = META.get(e.path, ("2 sept. 2026 à 16:30", "toi", "MG", 3))
    shared = SHARED.get(e.folder)
    readers = [avatar("MG", 20, solid=True), shared and avatar("AM", 20)]
    return h([v([lab("modifié"), h([avatar(ini, 20, solid=(ini == "MG")), t(f"{date} · {who}", size=12.5, lh=18)], gap=8, align="center")], gap=6),
              v([lab("lisible par"), h([h(readers, gap=4), t(f"dossier {e.folder}", size=12.5, lh=18)], gap=8, align="center")], gap=6),
              grow(),
              v([lab(f"{n} versions"), mono(f"{e.path}.gpg", size=12, color=C.text2, lh=20)], gap=6, align="max")],
             gap=32, pad=[14, 24, 16, 28], w="fill", align="min", fill=C.surface, stroke=C.line, sides=(1, 0, 0, 0))


def detail(e, revealed=False, otp_left=18, w=DW, h_=BODY, code=EXAMPLE_OTP):
    if revealed:
        pw = field_row("mot de passe", mono(EXAMPLE_PASSWORD, size=15, weight=500, lh=22),
                       h([act("masquer", "⌘R", "eyeoff"), act("copier", "↵", "copy")], gap=18, align="center"),
                       top=h([lab("mot de passe"), lab("· en clair, masqué dans 7 s", color=C.ink)], gap=6))
    else:
        pw = field_row("mot de passe", secret_dots(),
                       h([act("révéler", "⌘R", "eye"), act("copier", "↵", "copy")], gap=18, align="center"))
    rows = [pw,
            field_row("identifiant", t(e.user or "aucun", size=15, lh=22, color=C.ink if e.user else C.text2), e.user and act("copier", "⌘U", "copy")),
            field_row("adresse", t(e.url or "aucune", size=15, lh=22, color=C.ink if e.url else C.text2), e.url and act("ouvrir", "⌘O", "ext")),
            e.otp and otp_block(code, left=otp_left, frac=otp_left / 30),
            field_row("notes", t(NOTES.get(e.path, "Aucune note."), size=13, lh=19, color=C.ink if e.path in NOTES else C.text2, grow=True), last=True)]
    return v([detail_head(e, fav=e.path in ("mindlet/github", "mindlet/ovh", "banque/qonto", "mindlet/stripe")),
              v(rows, pad=[4, 24, 0, 28], w="fill"), vgrow(), meta_block(e)], w=w, h=h_, name="détail")


# ================================================================ pied
def foot(pairs=None, right=None, w=W - SB):
    pairs = pairs or [("↑↓", "parcourir"), ("↵", "mot de passe"), ("⌘↵", "code 2fa"), ("⌘E", "modifier"), ("⌘K", "actions")]
    right = right if right is not None else keys([("⌥ ESPACE", "recherche rapide")])
    return h([keys(pairs), grow(), right], pad=[0, 12, 0, 16], h=FOOT, w=w, align="center", fill=C.surface, stroke=C.line,
             sides=(1, 0, 0, 0), name="pied")


def foot_copied(what="mot de passe copié", where="mindlet/github", left=38, w=W - SB):
    """Le pied devient la confirmation : ce qui est dans le presse-papiers, et pour combien de temps."""
    row = h([rect(10, 10, fill=C.accent_inv), lab(what, color=C.on_inv), t(f"{where} · effacé du presse-papiers dans {left} s", size=12.5,
                                                                         color=C.on_inv2, lh=18), grow(),
             h([key("⌘⇧⌫", inverse=True), lab("effacer maintenant", color=C.on_inv2)], gap=6, align="center")], gap=10, pad=[0, 12, 0, 16],
            h=FOOT - 3, w="fill", align="center")
    return v([row, progress(left / 45, w=w, color=C.accent_inv, track=C.on_inv2, height=3)], w=w, h=FOOT,
             fill=C.inv, name="pied/copié")


def app(side, middle, right, foot_=None):
    """La fenêtre principale : barre latérale, puis liste et détail posés sur le pied."""
    return h([side, v([h([middle, right], w="fill"), foot_ or foot()], w=W - SB)], w=W, h=CH, name="contenu")


# ================================================================ 1. la fenêtre principale
def main_window(sel="mindlet/github", revealed=False, copied=False, dark=False):
    with theme(DARK if dark else LIGHT):
        e = BY[sel]
        content = app(sidebar("Tout"), list_all(sel), detail(e, revealed=revealed), copied and foot_copied())
    return win(content, dark=dark)


def otp_window():
    order = ["mindlet/github", "mindlet/ovh", "mindlet/stripe", "mindlet/apple-developer", "mindlet/cloudflare", "banque/paypal",
             "mindlet/scaleway", "perso/github", "clients/boulangerie-ovh", "clients/cave-shopify"]
    codes = ["482 913", "117 046", "930 258", "664 501", "205 839", "771 364", "058 127", "349 672", "816 490", "523 705"]
    sel = "mindlet/ovh"
    rows = []
    for p, c in zip(order, codes):
        e = BY[p]
        on = p == sel
        rows.append(entry_row(e, sel=on, with_folder=True,
                              right=t(c, size=15, weight=500, fam=MONO, lh=20, tnum=True, color=C.on_accent if on else C.ink)))
    head = v([h([t("Codes 2FA", size=15, weight=600, lh=20), lab(f"{len(order)} comptes"), grow(), h([icon("plus"), key("⌘N")], gap=6,
                                                                                                    pad=[4, 6, 4, 6], align="center", stroke=C.ink)],
                gap=10, pad=[0, 12, 0, 16], h=48, w="fill", align="center"), hr(),
              v([h([lab("tous les codes changent dans 18 s", color=C.ink)], w="fill", align="center", h=20),
                 progress(0.6, w="fill", height=3)], gap=6, pad=[5, 12, 5, 16], w="fill", fill=C.surface), hr()], w="fill")
    content = app(sidebar("Codes 2FA"), list_col(head, rows), detail(BY[sel], code="117 046"),
                  foot([("↑↓", "parcourir"), ("⌘↵", "copier le code"), ("↵", "mot de passe"), ("⌘E", "modifier"), ("⌘K", "actions")]))
    return win(content)


def s_main():
    return section(
        "La fenêtre principale",
        "Trois colonnes, des filets, aucun arrondi à l'intérieur. La barre latérale dit où l'on est, la liste dit quoi, le détail dit tout. "
        "Le violet suit le clavier : une seule ligne est violette, celle sur laquelle ↵ va agir.",
        [scr("01 Entrée sélectionnée", main_window(),
             "Mehdi ouvre l'application pour gérer, pas pour copier vite (ça, c'est ⌥ Espace). Il parcourt aux flèches ; le détail suit. "
             "Les touches sont les mêmes que dans la fenêtre flottante : ↵ copie le mot de passe, ⌘↵ le code. Le mot de passe reste masqué. "
             "En bas du détail : qui a modifié, qui peut lire, et le fichier réel, parce que tout ça n'est que `pass`.",
             tags=("proto",),
             sys_="Fenêtre, feux et barre de titre : macOS. Depuis macOS 27, la barre latérale va jusqu'au bord de la fenêtre et toutes les "
                  "fenêtres ont le même rayon de coin, plus serré (valeur exacte à vérifier)."),
         scr("02 Mot de passe révélé, puis copié", main_window(revealed=True, copied=True),
             "⌘R révèle, en chasse fixe pour distinguer 0 et O, l et 1. L'étiquette dit que c'est en clair et pour combien de temps ; "
             "il se masque seul après 10 s et dès que la fenêtre perd le focus, comme dans la fenêtre flottante. Après ↵, le pied devient la confirmation : quoi, d'où, "
             "et le compte à rebours avant l'effacement du presse-papiers. Deuxième et dernière zone violette : ce qui va partir.",
             tags=("proto",),
             sys_="La copie est marquée « à ne pas conserver » pour les gestionnaires de presse-papiers (type org.nspasteboard.ConcealedType, "
                  "convention suivie par la plupart ; à vérifier pour le presse-papiers universel d'Apple)."),
         scr("03 Vue « Codes 2FA »", otp_window(),
             "⌘3 ne garde que les comptes qui ont un code. La liste montre les codes eux-mêmes : on lit, on tape, sans rien ouvrir. "
             "Tous les codes de 30 s tournent ensemble, donc un seul compte à rebours, en tête de liste, plutôt que dix barres qui bougent. "
             "↵ garde son sens partout (mot de passe) ; le code reste sur ⌘↵.",
             tags=("proto",)),
         scr("04 Thème sombre", main_window(dark=True),
             "Le même écran sur fond Nuit. Le violet garde son rôle et son contraste (9,6:1 avec le texte). Les filets passent en gris ardoise, "
             "les surfaces montent d'un cran au lieu de s'assombrir.",
             tags=("proto", "sombre"))])


# ================================================================ 2. écrire
def cols(*fields, gap_=12):
    return h(list(fields), gap=gap_, w="fill", align="min")


def area(label, text, lines=3, help_=None):
    """Champ de plusieurs lignes."""
    return v([lab(label), h([t(text, size=14, lh=20, grow=True)], pad=[9, 12, 9, 12], w="fill", h=18 + 20 * lines, fill=C.surface, stroke=C.line),
              help_ and t(help_, size=12, color=C.text2, grow=True)], gap=6, w="fill")


def chips(label, options, selected=0):
    """Choix du dossier : les dossiers existants, en étiquettes. Le choisi est plein."""
    cells = [tag(o + " /", solid=True) if i == selected else tag(o + " /", color=C.ink) for i, o in enumerate(options)]
    return h([lab(label)] + cells, gap=6, align="center")


def readers(folder, extra=None, label="lisible par"):
    who = [avatar("MG", 20, solid=True), SHARED.get(folder) and avatar("AM", 20), extra and avatar(extra, 20)]
    return h([lab(label), h(who, gap=4)], gap=8, align="center")


def slider(frac, w=200):
    a = round((w - 10) * frac)
    return h([rect(a, 2, fill=C.ink), rect(10, 18, fill=C.ink), rect(w - 10 - a, 2, fill=C.line)], w=w, align="center", name="curseur")


def detail_edit(e):
    head = v([h([v([lab("modification"), t(e.path, size=24, weight=600, lh=30, ls="-1%")], gap=2), grow(),
                 btn("Annuler", "secondary", k="ESC", size="s"), btn("Enregistrer", k="⌘↵", size="s")], gap=8, pad=[18, 24, 16, 28], w="fill",
                align="max"), hr(C.ink)], w="fill")
    pw = v([field("mot de passe", "x", secret=True, focus=True,
                  trailing=h([act("révéler", "⌘R", "eye"), act("générer", "⌘G", "bolt")], gap=16, align="center")),
            h([meter(4, label="très fort · 131 bits"), grow(), lab("changé · l'ancien reste dans l'historique", color=C.ink)], w="fill",
              align="center")], gap=8, w="fill")
    otp = v([lab("code 2fa"),
             h([icon("check"), t("Configuré : GitHub, 6 chiffres, toutes les 30 s", size=14, lh=20, grow=True),
                btn("Remplacer", "ghost", size="s"), btn("Retirer", "danger", size="s")], gap=10, pad=[5, 6, 5, 12], w="fill", align="center",
               fill=C.surface, stroke=C.line)], gap=6, w="fill")
    body = v([cols(field("dossier", e.folder, trailing=icon("down", color=C.text2)), field("nom", e.name)),
              cols(field("identifiant", e.user), field("adresse", e.url, help_="Sert au remplissage automatique.")),
              pw, otp, area("notes", NOTES.get(e.path, ""), lines=2),
              h([btn("Ajouter un champ", "ghost", ico="plus", size="s"), t("Un fichier pass accepte n'importe quelle ligne « nom : valeur ».",
                                                                           size=12, color=C.text2, lh=17)], gap=4, align="center")],
             gap=16, pad=[20, 24, 0, 28], w="fill")
    note = h([banner("Enregistrer crée la version 5 et l'envoie à Anthony. La version 4 reste dans l'historique.", "info")],
             pad=[0, 24, 20, 28], w="fill")
    return v([head, body, vgrow(), note], w=DW, h=BODY, name="détail/édition")


def edit_window():
    e = BY["mindlet/github"]
    return win(app(sidebar("Tout"), list_all(e.path), detail_edit(e),
                   foot([("⇥", "champ suivant"), ("⌘G", "générer"), ("⌘R", "révéler"), ("⌘↵", "enregistrer"), ("ESC", "annuler")], right=False)))


def generator(w=332):
    out = h([mono(EXAMPLE_PASSWORD, size=15, weight=500, lh=22), grow(), act("un autre", "⌘G")], pad=[10, 10, 10, 12], gap=8, w="fill",
            fill=C.bg, stroke=C.ink, align="center")
    opt = lambda on, label, hint: h([check(on, label), grow(), mono(hint, size=11, color=C.text2, lh=16)], w="fill", align="center")
    return v([lab("mot de passe · généré"), out,
              h([meter(4, label="très fort · 131 bits"), grow()], w="fill", align="center"),
              t("À casser : des milliards d'années, même avec tout le matériel du monde.", size=12, color=C.text2, lh=17, grow=True),
              gap(2), segmented(["Aléatoire", "Mots", "Code PIN"], 0, w="fill"),
              h([lab("longueur"), slider(0.42, w=w - 32 - 164), grow(), mono("20", size=13, weight=500), key("← →", color=C.text2)], gap=10, w="fill",
                align="center"),
              opt(True, "Chiffres", "0-9"), opt(True, "Symboles", "!@#-"), opt(False, "Sans caractères ambigus", "0 O l 1")],
             gap=10, pad=16, w=w, fill=C.surface, stroke=C.line, name="générateur")


def new_sheet():
    left = v([field("nom", "mindlet/notion", focus=True, mono_=True),
              chips("ranger dans", ["mindlet", "clients", "banque", "perso"], 0),
              t("Le nom et le dossier restent lisibles en clair dans le dépôt Git. Seul le contenu du fichier est chiffré : pas de secret dans un nom.",
                size=12, color=C.text2, lh=17, grow=True),
              gap(2), field("identifiant", "contact@exemple.fr"), field("adresse", "notion.so", help_="Sert au remplissage automatique."),
              h([btn("Ajouter un code 2FA", "secondary", k="⌘2", ico="clock", size="s")], w="fill")], gap=12, w="fill")
    body = [h([left, generator()], gap=24, w="fill", align="min")]
    return sheet("nouvelle entrée", "Un compte, un fichier.", body,
                 [btn("Annuler", "secondary", k="ESC"), btn("Créer mindlet/notion", k="⌘↵")], w=820, info=readers("mindlet"))


def new_window():
    base = app(sidebar("Tout"), list_all("mindlet/github"), detail(BY["mindlet/github"]))
    return win(over(base, new_sheet(), 820, y=62))


def qr(n=21, m=5, seed=11):
    """Un faux QR code (motifs de repérage justes, modules tirés au hasard) : il ne code rien."""
    import random
    r = random.Random(seed)
    g = [[r.random() < 0.5 for _ in range(n)] for _ in range(n)]
    for ox, oy in ((0, 0), (n - 7, 0), (0, n - 7)):
        for y in range(-1, 8):
            for x in range(-1, 8):
                X, Y = ox + x, oy + y
                if 0 <= X < n and 0 <= Y < n:
                    inside = 0 <= x < 7 and 0 <= y < 7
                    g[Y][X] = inside and (x in (0, 6) or y in (0, 6) or (2 <= x <= 4 and 2 <= y <= 4))
    rows = []
    for row in g:
        runs, cur, ln = [], row[0], 0
        for c in row:
            if c == cur:
                ln += 1
            else:
                runs.append((cur, ln))
                cur, ln = c, 1
        runs.append((cur, ln))
        rows.append(h([rect(ln * m, m, fill="#0B0C0F" if on else "#FFFFFF") for on, ln in runs]))
    return v(rows, name="qr")


# Ce que macOS, Safari ou un site dessinent : gris neutres, coins du système. Jamais nos couleurs.
G0, G1, G2, G3, G4, G5 = "#FFFFFF", "#F4F4F5", "#E4E4E7", "#C9C9CE", "#77777D", "#1D1D1F"


def otp_sheet():
    page = v([h([rect(8, 8, fill=G3, radius=4), rect(8, 8, fill=G3, radius=4), rect(8, 8, fill=G3, radius=4), gap(6),
                 h([t("gitlab.com/-/profile/two_factor_auth", size=10, color=G4, lh=14)], pad=[2, 10, 2, 10], fill=G0, radius=5, w="fill")],
                gap=5, pad=[7, 10, 7, 10], w="fill", align="center", fill=G2),
              h([v([t("Activer la double authentification", size=13, weight=600, color=G5, lh=18, grow=True),
                    t("Scanne ce QR code avec ton application, puis saisis le code affiché.", size=11, color=G4, lh=15, grow=True),
                    gap(4), rect(120, 22, fill=G0, stroke=G3, radius=4), rect(64, 22, fill=G3, radius=4)], gap=6, w="fill"),
                 h([qr()], pad=6, fill="#FFFFFF", stroke=C.ink, sw=2, dash=[6, 4])], gap=14, pad=14, w="fill", align="min", fill=G0)],
             w=372, stroke=G3, radius=8, clip=True, fill=G0, name="capture")
    left = v([lab("ce que chjave voit à l'écran"), page,
              t("Safari, fenêtre au premier plan. Le cadre pointillé est le QR code repéré.", size=12, color=C.text2, lh=17, grow=True)], gap=8, w=372)
    right = v([lab("trouvé"), t("GitLab", size=20, weight=600, lh=26), t("contact@exemple.fr", size=14, color=C.text2, lh=20),
               mono("TOTP · SHA-1 · 6 chiffres · 30 s", size=11, color=C.text2, lh=16), gap(6),
               otp_code("930 258", size=34), progress(0.8, w="fill"),
               t("Le code se calcule déjà. Tape-le sur le site pour valider l'activation, puis ajoute.", size=12.5, color=C.text2, lh=18, grow=True)],
              gap=6, w="fill")
    body = [segmented(["Lire l'écran", "Coller une URI otpauth://", "Saisir la clé à la main"], 0, w="fill"),
            h([left, right], gap=24, w="fill", align="min"),
            banner("Rien n'est envoyé nulle part : le QR code est lu sur ton écran, ici. La clé du code est rangée dans le fichier chiffré.", "info")]
    return sheet("mindlet/gitlab", "Ajouter un code 2FA.", body,
                 [btn("Annuler", "secondary", k="ESC"), btn("Ajouter à mindlet/gitlab", k="↵")], w=760,
                 info=keys([("⌘V", "coller une uri"), ("⌘⇧R", "relire l'écran")]))


def otp_add_window():
    e = BY["mindlet/gitlab"]
    base = app(sidebar("Tout"), list_all(e.path), detail(e))
    return win(over(base, otp_sheet(), 760, y=70))


def who_line(label, folder, extra=None, note=None):
    who = [avatar("MG", 24, solid=True), SHARED.get(folder) and avatar("AM", 24), extra and avatar(extra, 24)]
    names = "Mehdi" + (", Anthony" if SHARED.get(folder) else " seul")
    return h([lab(label, w=64), mono(folder + "/", size=13, weight=500, w=96), h(who, gap=4), t(names, size=13, lh=18), grow(),
              note and lab(note, color=C.ink)], gap=12, w="fill", align="center", pad=[10, 12, 10, 12])


def move_sheet():
    body = [cols(v([lab("aujourd'hui"), h([mono("banque/qonto", size=14, lh=20)], pad=[9, 12, 9, 12], w="fill", stroke=C.line)], gap=6, w="fill"),
                 field("nouveau chemin", "mindlet/qonto", focus=True, mono_=True)),
            chips("ranger dans", ["mindlet", "clients", "banque", "perso"], 0),
            v([who_line("avant", "banque"), hr(), who_line("après", "mindlet", note="+ 1 personne")], w="fill", stroke=C.line, fill=C.surface),
            banner("Anthony pourra lire cette entrée dès le prochain envoi. Elle sera re-chiffrée pour vos deux clés.", "warn"),
            t("Renommer, c'est le même geste : change seulement la fin du chemin. L'historique suit le fichier.", size=12.5, color=C.text2, lh=18,
              grow=True)]
    return sheet("déplacer ou renommer", "Changer de dossier change qui peut lire.", body,
                 [btn("Annuler", "secondary", k="ESC"), btn("Déplacer et partager", k="⌘↵")], w=640,
                 info=keys([("⇥", "compléter le dossier")]))


def move_window():
    e = BY["banque/qonto"]
    rows = [group_row("banque")] + [entry_row(x, sel=(x.path == e.path)) for x in in_folder("banque")]
    rows += [group_row("perso")] + [entry_row(x) for x in in_folder("perso")]
    base = app(sidebar("Tout"), list_col(list_header("Tout", f"{TOTAL} entrées"), rows), detail(e))
    return win(over(base, move_sheet(), 640, y=96))


def fact(ico, title, text):
    return h([icon(ico), v([t(title, size=13.5, weight=600, lh=19), t(text, size=13, color=C.text2, lh=19, grow=True)], gap=2, w="fill")],
             gap=12, w="fill", align="min")


def delete_sheet():
    body = [t("L'entrée disparaît de la liste, chez toi et chez Anthony, dès le prochain envoi.", size=14, lh=21, grow=True),
            v([fact("history", "Restaurable", "Depuis la Corbeille, ou depuis l'historique du dossier. Rien n'expire."),
               hr(),
               fact("warn", "Jamais tout à fait effacée",
                    "Le fichier chiffré reste dans l'historique Git, chez tous ceux qui ont le dépôt. Si ce mot de passe ne doit plus "
                    "servir, change-le ou ferme le compte sur figma.com.")], gap=14, pad=16, w="fill", fill=C.surface, stroke=C.line)]
    return sheet("supprimer", "Mettre mindlet/figma à la corbeille ?", body,
                 [btn("Annuler", "secondary", k="ESC"), btn("Mettre à la corbeille", "danger", k="⌘⌫", ico="trash")], w=600,
                 info=t("↵ ne supprime jamais.", size=12, color=C.text2, lh=17))


def delete_window():
    e = BY["mindlet/figma"]
    base = app(sidebar("Tout"), list_all(e.path), detail(e))
    return win(over(base, delete_sheet(), 600, y=150))


def trash_window():
    gone = [E("clients", "ancien-hebergeur", "admin", "panel.hebergeur.exemple", False, ""), E("perso", "vieux-forum", "mehdi", "forum.exemple", False, "")]
    subs = ["clients · supprimée le 21 nov. par Anthony", "perso · supprimée le 9 nov. par toi"]
    rows = [entry_row(e, sel=(i == 0), sub=s, right=False) for i, (e, s) in enumerate(zip(gone, subs))]
    lst = list_col(list_header("Corbeille", "2 entrées", new=False), rows + [
        v([t("La corbeille est une vue de l'historique Git : les entrées supprimées, retrouvées dans les anciennes versions du dépôt. "
             "Elle ne se vide pas toute seule.", size=12, color=C.text2, lh=17, grow=True)], pad=[14, 16, 14, 16], w="fill")])
    e = gone[0]
    head = detail_head(e, fav=False, actions=[btn("Restaurer dans clients/", k="⌘⌫", size="s"), btn("Historique", "ghost", k="⌘Y", size="s")])
    body = v([h([banner("Supprimée par Anthony le 21 nov. Tu peux encore tout lire et tout copier.", "info")], pad=[14, 0, 6, 0], w="fill"),
              field_row("mot de passe", secret_dots(), h([act("révéler", "⌘R", "eye"), act("copier", "↵", "copy")], gap=18, align="center")),
              field_row("identifiant", t(e.user, size=15, lh=22), act("copier", "⌘U", "copy")),
              field_row("adresse", t(e.url, size=15, lh=22), act("ouvrir", "⌘O", "ext")),
              field_row("notes", t("Hébergement du site de l'atelier jusqu'en 2026. Compte à fermer.", size=13, lh=19, grow=True), last=True)],
             pad=[4, 24, 0, 28], w="fill")
    meta = h([v([lab("supprimée"), h([avatar("AM", 20), t("21 nov. 2026 à 10:04 · Anthony", size=12.5, lh=18)], gap=8, align="center")], gap=6),
              grow(),
              v([lab("3 versions · la dernière du 2 sept."), mono("clients/ancien-hebergeur.gpg", size=12, color=C.text2, lh=20)], gap=6, align="max")],
             gap=32, pad=[14, 24, 16, 28], w="fill", align="min", fill=C.surface, stroke=C.line, sides=(1, 0, 0, 0))
    det = v([head, body, vgrow(), meta], w=DW, h=BODY)
    return win(app(sidebar("Corbeille"), lst, det, foot([("↑↓", "parcourir"), ("⌘⌫", "restaurer"), ("↵", "mot de passe"), ("⌘Y", "historique")])))


def s_write():
    return section(
        "Écrire",
        "Modifier, créer, ranger, supprimer. Chaque écriture est un commit : l'application dit toujours ce qui va être enregistré, "
        "et qui le recevra. Une décision qui bloque la fenêtre se prend dans une feuille, posée dessus.",
        [scr("05 Modifier une entrée", edit_window(),
             "⌘E transforme le détail en formulaire, sur place : la liste ne bouge pas, on sait toujours où l'on est. Tous les champs du "
             "fichier sont là, dans le même ordre qu'à la lecture. Le bandeau du bas annonce la conséquence avant qu'on valide : une "
             "nouvelle version, envoyée à l'associé. ⌘↵ enregistre, parce que ↵ doit pouvoir aller à la ligne dans les notes.",
             tags=("proto",)),
         scr("06 Nouvelle entrée, avec le générateur", new_window(),
             "⌘N. À gauche ce qu'on tape, à droite ce que Chjave propose : le mot de passe est déjà généré, visible parce qu'on vient de le "
             "créer. Trois familles (aléatoire, mots à dicter, code PIN), la force en bits et en temps plutôt qu'en adjectif. C'est ici, "
             "une fois, qu'on dit que les noms sont lisibles dans le dépôt. Le pied de la feuille montre qui pourra lire.",
             tags=("proto",)),
         scr("07 Ajouter un code 2FA", otp_add_window(),
             "Le site affiche un QR code : Chjave le lit à l'écran, sans téléphone. Il montre ce qu'il a vu, ce qu'il a compris, et le "
             "premier code, à taper sur le site pour terminer l'activation. Deux autres voies au clavier : coller une URI, saisir la clé.",
             tags=("ensuite",),
             sys_="La lecture de l'écran demande l'autorisation « Enregistrement de l'écran » (libellé et fréquence du rappel sous macOS 27 : "
                  "à vérifier). La page du site est dessinée en gris : elle n'est pas à nous."),
         scr("08 Déplacer ou renommer", move_window(),
             "⌘⇧M. Dans pass, le dossier décide de qui peut déchiffrer : déplacer une entrée, c'est parfois la partager. La feuille montre "
             "l'avant et l'après, personne par personne, et le bouton dit les deux choses qu'il fait. Aucune surprise après coup.",
             tags=("ensuite",)),
         scr("09 Supprimer", delete_window(),
             "⌘⌫ demande confirmation, et la confirmation se fait avec la même touche : ↵ ne supprime jamais, on ne détruit pas par réflexe. "
             "Le texte est honnête sur ce que Git garde : la suppression range, elle n'efface pas un secret déjà partagé.",
             tags=("proto",)),
         scr("10 Corbeille", trash_window(),
             "Les entrées supprimées restent consultables : on peut encore copier un ancien mot de passe pour fermer un compte. "
             "⌘⌫ remet l'entrée à sa place, comme dans le Finder. Pas de bouton « vider » : on ne promet pas un effacement que Git ne fait pas.",
             tags=("ensuite",))])


# ================================================================ 3. historique
VERSIONS = [  # (n°, date, heure, auteur, initiales, ce qui a changé, commit)
    (4, "12 nov. 2026", "09:14", "Anthony", "AM", "mot de passe et notes", "a3f9c1e"),
    (3, "2 sept. 2026", "16:30", "toi", "MG", "code 2FA ajouté", "7be02d4"),
    (2, "14 mars 2026", "11:02", "toi", "MG", "identifiant changé", "c41e8a9"),
    (1, "8 janv. 2026", "10:47", "toi", "MG", "création", "19d7f30"),
]


def version_row(ver, sel=False, current=False):
    n, date, hour, who, ini, what, _ = ver
    fg = C.on_accent if sel else C.ink
    fg2 = C.on_accent if sel else C.text2
    return v([h([v([h([t(f"{date} · {hour}", size=14, weight=500, color=fg, lh=20), grow(), current and tag("actuelle", color=fg)], gap=8, w="fill",
                      align="center"),
                    h([avatar(ini, 16, solid=(ini == "MG")), t(f"{who} · {what}", size=12, color=fg2, lh=16)], gap=6, align="center")], gap=4, w="fill"),
                 mono(f"v{n}", size=11, color=fg2, lh=16)], gap=10, pad=[9, 12, 9, 16], w="fill", align="min", fill=C.accent if sel else None), hr()],
             w="fill")


def history_list(sel=3):
    head = v([h([t("Historique", size=15, weight=600, lh=20), lab("4 versions"), grow()], gap=10, pad=[0, 12, 0, 16], h=48, w="fill", align="center"),
              hr(),
              h([key("ESC", color=C.text2), lab("retour à"), lab("mindlet/github", color=C.ink)], gap=8, pad=[0, 12, 0, 16], h=36, w="fill",
                align="center", fill=C.surface), hr()], w="fill")
    rows = [version_row(ver, sel=(ver[0] == sel), current=(i == 0)) for i, ver in enumerate(VERSIONS)]
    tail = v([t("Chaque enregistrement est un commit Git, signé par son auteur. Rien n'est jamais écrasé : on peut toujours revenir en arrière.",
                size=12, color=C.text2, lh=17, grow=True)], pad=[14, 16, 14, 16], w="fill")
    return list_col(head, rows + [tail])


def cmp_row(label, old, new, same=True, extra=None, last=False):
    state = lab("identique") if same else tag("différent", solid=True)
    return v([h([lab(label, w=96), v([old, extra], gap=8, w=180), v([new], w=180), grow(), state], gap=12, pad=[12, 0, 12, 0], w="fill", align="min"),
              not last and hr()], w="fill")


def history_detail():
    n, date, hour, who, ini, what, commit = VERSIONS[1]
    head = v([h([v([h([lab("mindlet/github"), lab("·", color=C.text3), lab(f"version {n} sur 4")], gap=6),
                    t(f"{date} à {hour}", size=24, weight=600, lh=30, ls="-1%")], gap=2), grow(),
                 btn("Restaurer cette version", "secondary", k="⌘⇧R", size="s")], gap=8, pad=[18, 24, 16, 28], w="fill", align="max"), hr(C.ink)],
             w="fill")
    val = lambda s, c=None: t(s, size=13.5, lh=19, color=c, grow=True)
    changed = v([lab("ce que cette version a apporté"),
                 h([icon("plus"), t("Code 2FA ajouté", size=14, weight=500, lh=20), grow(), avatar("MG", 20, solid=True),
                    t("par toi, sur ce Mac", size=12.5, color=C.text2, lh=18)], gap=10, pad=[10, 12, 10, 12], w="fill", align="center",
                   fill=C.surface, stroke=C.line)], gap=8, w="fill")
    table = v([h([lab("champ", w=96), lab("cette version", w=180), lab("aujourd'hui (v4)", w=180)], gap=12, pad=[0, 0, 8, 0], w="fill"), hr(C.ink),
               cmp_row("mot de passe", secret_dots(14), secret_dots(14), same=False,
                       extra=h([h([icon("eye", color=C.text2), key("⌘R")], gap=6, align="center"),
                                h([icon("copy", color=C.text2), key("↵")], gap=6, align="center")], gap=14, align="center")),
               cmp_row("identifiant", val("contact@exemple.fr"), val("contact@exemple.fr")),
               cmp_row("adresse", val("github.com"), val("github.com")),
               cmp_row("code 2fa", val("GitHub, 6 chiffres"), val("même clé")),
               cmp_row("notes", val("Compte propriétaire de l'organisation."),
                       val("Compte propriétaire de l'organisation. Les codes de secours sont imprimés, dans le coffre du bureau."), same=False,
                       last=True)], w="fill")
    body = v([changed, v([lab("cette version, comparée à aujourd'hui"), gap(4), table], gap=6, w="fill")], gap=22, pad=[18, 24, 0, 28], w="fill")
    strip = h([lab("commit"), mono(commit, size=12, weight=500, lh=18), mono("Ajout du code 2FA à mindlet/github", size=12, color=C.text2, lh=18), grow(),
               act("copier le n° de commit", "⌘⇧C")], gap=10, pad=[12, 24, 12, 28], w="fill", align="center", fill=C.surface, stroke=C.line,
              sides=(1, 0, 0, 0))
    return v([head, body, vgrow(), strip], w=DW, h=BODY, name="détail/version")


def history_base():
    return app(sidebar("Tout"), history_list(), history_detail(),
               foot([("↑↓", "parcourir les versions"), ("↵", "copier ce mot de passe"), ("⌘R", "révéler"), ("⌘⇧R", "restaurer"), ("ESC", "retour")],
                    right=False))


def restore_sheet():
    row = lambda on, label, text: h([check(on), t(label, size=13.5, weight=600, lh=19, w=110), t(text, size=13, color=C.text2, lh=19, grow=True)],
                                    gap=10, w="fill", align="min")
    body = [t("Chjave ne réécrit pas l'histoire. Il crée une version 5 avec ce que tu coches ; la version 4 d'Anthony reste dans l'historique, "
              "restaurable elle aussi.", size=14, lh=21, grow=True),
            v([lab("ce qui revient à l'état du 2 sept."), gap(2),
               row(True, "Mot de passe", "Celui d'avant le changement d'Anthony."),
               row(False, "Notes", "On garde les notes d'aujourd'hui."),
               hr(),
               t("Identifiant, adresse et code 2FA sont identiques dans les deux versions.", size=12.5, color=C.text2, lh=18, grow=True)],
              gap=10, pad=16, w="fill", fill=C.surface, stroke=C.line),
            banner("Le site, lui, attend peut-être le mot de passe actuel. Connecte-toi pour vérifier avant de fermer cette fenêtre.", "warn")]
    return sheet("mindlet/github · version 3", "Restaurer le mot de passe du 2 sept. ?", body,
                 [btn("Annuler", "secondary", k="ESC"), btn("Restaurer en version 5", k="⌘↵")], w=640, info=readers("mindlet", label="envoyé à"))


def s_history():
    return section(
        "Historique",
        "Ce que pass sait faire et que les autres gestionnaires font mal : chaque modification est un commit Git. On voit qui a changé quoi, "
        "quand, et on revient en arrière sans rien perdre. Les anciens secrets restent masqués, comme les actuels.",
        [scr("11 Les versions d'une entrée", win(history_base()),
             "⌘Y depuis une entrée. La liste devient celle de ses versions ; la barre latérale reste, ESC ramène à l'entrée. À droite, deux "
             "réponses : ce que cette version a apporté, et en quoi elle diffère d'aujourd'hui, champ par champ. L'ancien mot de passe est "
             "« différent », jamais affiché : on le révèle ou on le copie exprès. C'est le cas d'usage réel : le site a refusé le nouveau, "
             "il faut l'ancien, tout de suite.",
             tags=("ensuite",)),
         scr("12 Restaurer une version", win(over(history_base(), restore_sheet(), 640, y=120)),
             "⌘⇧R. La restauration est une nouvelle version, pas un retour en arrière : rien ne se perd, et l'associé le voit dans son "
             "journal. On choisit champ par champ ce qui revient, parce qu'on veut souvent l'ancien mot de passe mais pas les anciennes "
             "notes. Le bandeau rappelle la seule chose que Chjave ne peut pas vérifier : ce que le site attend.",
             tags=("ensuite",))])


# ================================================================ 4. partage
CAMILLE = ("CR", "Camille Rossi", "clé 83B7 5D04 E1A9 6C32")


def person_row(ini, name, fp, you=False, checked="vérifiée le 14 mars 2025", kind="ed25519 · sans expiration", removable=True, last=False):
    return v([h([avatar(ini, 32, solid=you),
                 v([h([t(name, size=14, weight=600, lh=20), you and tag("toi")], gap=8, align="center"), mono(fp, size=12, color=C.text2, lh=18)], gap=1),
                 grow(),
                 v([h([icon("check", size=12), lab(checked)], gap=6, align="center"), lab(kind)], gap=2, align="max"),
                 h([removable and act("retirer", "⌘⌫")], w=96, justify="max")], gap=14, pad=[12, 0, 12, 0], w="fill", align="center"),
              not last and hr()], w="fill")


def folder_detail(people=2):
    rows = [person_row(*PEOPLE[0], you=True, removable=False, checked="ta clé", last=False),
            person_row(*PEOPLE[1], checked="vérifiée le 14 mars 2025", last=(people == 2))]
    if people == 3:
        rows.append(person_row(*CAMILLE, checked="vérifiée le 4 déc. 2026", kind="ed25519 · expire le 2 juin 2028", last=True))
    head = v([h([v([h([lab("dossier"), tag("partagé", color=C.ink)], gap=8, align="center"),
                    t("clients", size=24, weight=600, lh=30, ls="-1%")], gap=2), grow(),
                 btn("Ajouter une personne", "secondary", k="⌘⇧A", size="s")], gap=8, pad=[18, 24, 16, 28], w="fill", align="max"), hr(C.ink)],
             w="fill")
    facts = v([fact("lock", f"Chiffré pour {people} clés, et pour elles seules",
                    "Chacune des 6 entrées est chiffrée pour ces clés. La liste est dans le fichier clients/.gpg-id."),
               fact("eye", "Les noms restent visibles",
                    "Toute personne qui a accès au dépôt Git lit les noms des entrées, même sans clé."),
               fact("branch", "Recevoir les fichiers se règle ailleurs",
                    "Déchiffrer ne suffit pas, il faut aussi avoir le dépôt. Ses accès se gèrent sur GitHub, pas ici.")],
              gap=14, pad=16, w="fill", fill=C.surface, stroke=C.line)
    body = v([v([lab(f"peuvent déchiffrer les 6 entrées · {people} personnes"), gap(2), hr(C.ink)] + rows, w="fill", gap=0),
              v([lab("ce que ça veut dire"), facts], gap=8, w="fill")], gap=20, pad=[18, 24, 0, 28], w="fill")
    return v([head, body], w=DW, h=BODY, name="détail/dossier")


def share_base(people=2):
    return app(sidebar("clients", focus=True, people={"clients": people}), list_folder("clients"), folder_detail(people),
               foot([("↑↓", "parcourir"), ("⌘⇧A", "ajouter une personne"), ("⌘⌫", "retirer"), ("⇥", "entrées du dossier")], right=False))


def stepper(labels, current):
    cells = []
    for i, label in enumerate(labels):
        if i < current:
            badge = h([icon("check", size=12)], w=20, h=20, stroke=C.ink, align="center", justify="center")
        else:
            on = i == current
            badge = h([t(str(i + 1), size=10, weight=600, fam=MONO, color=C.on_inv if on else C.text2, lh=14)], w=20, h=20,
                      fill=C.inv if on else None, stroke=C.ink if on else C.text3, align="center", justify="center")
        cells.append(h([badge, lab(label, color=C.ink if i <= current else C.text2)], gap=8, align="center"))
        if i < len(labels) - 1:
            cells.append(rect(32, 1, fill=C.ink if i < current else C.line))
    return h(cells, gap=10, align="center")


def add_person_sheet():
    card = h([avatar("CR", 40), v([t("Camille Rossi", size=16, weight=600, lh=22), t("camille@exemple.fr", size=13, color=C.text2, lh=18)], gap=0),
              grow(), v([lab("importée de camille-rossi.asc"), lab("ed25519 · expire le 2 juin 2028")], gap=2, align="max")], gap=14, pad=[12, 14, 12, 14],
             w="fill", align="center", fill=C.surface, stroke=C.line)
    fp = v([lab("empreinte de sa clé · 40 caractères"),
            mono("7F3A 91C2 0B5E 44D8 A6F1", size=24, weight=500, lh=32), mono("2C9E 83B7 5D04 E1A9 6C32", size=24, weight=500, lh=32)],
           gap=4, pad=[14, 16, 14, 16], w="fill", stroke=C.ink)
    body = [stepper(["clé publique", "empreinte", "re-chiffrement"], 1), card, fp,
            t("Appelle Camille, ou vois-la, et fais-lui lire ces 40 caractères depuis son ordinateur. Un message ou un e-mail ne prouve rien : "
              "c'est ce contrôle, et lui seul, qui garantit que la clé est la sienne.", size=13.5, lh=20, grow=True),
            check(True, "Elle me l'a lue : les 40 caractères correspondent."),
            h([lab("ensuite"), t("6 entrées de clients/ re-chiffrées pour 3 clés, un commit, envoyé à Anthony.", size=13, color=C.text2, lh=18, grow=True)],
              gap=12, w="fill", align="center")]
    return sheet("clients · ajouter une personne", "Est-ce bien la clé de Camille ?", body,
                 [btn("Annuler", "secondary", k="ESC"), btn("Re-chiffrer 6 entrées pour 3 clés", k="⌘↵")], w=680,
                 info=keys([("⌘C", "copier l'empreinte")]))


def remove_person_sheet():
    sites = [("atelier-wordpress", "atelier.exemple/wp-admin"), ("boulangerie-ovh", "ovh.com"), ("cave-shopify", "admin.shopify.com"),
             ("garage-google", "accounts.google.com"), ("gitea-atelier", "git.atelier.exemple"), ("wifi-bureau", "sur la box du bureau")]
    cell = lambda n, u: h([check(True), v([t(n, size=13.5, weight=500, lh=19), t(u, size=12, color=C.text2, lh=16)], gap=0)], gap=10, w="fill",
                          align="min")
    grid = v([h([cell(*sites[i]), cell(*sites[i + 3])], gap=16, w="fill") for i in range(3)], gap=10, w="fill")
    body = [banner("Camille garde ce qu'elle a déjà pu lire.", "warn"),
            t("Sa copie du dépôt contient les 6 entrées, et sa clé les ouvre toujours. La retirer protège ce qui sera écrit ensuite, pas ce "
              "qui existe déjà. La seule vraie révocation, c'est de changer les mots de passe.", size=14, lh=21, grow=True),
            v([lab("à changer sur les sites · 6 mots de passe"), gap(4), grid], gap=6, pad=16, w="fill", fill=C.surface, stroke=C.line),
            t("Chjave les inscrit dans Santé comme « à changer » et les coche à mesure que tu les renouvelles.", size=12.5, color=C.text2,
              lh=18, grow=True)]
    return sheet("clients · retirer une personne", "Retirer Camille de clients/ ?", body,
                 [btn("Annuler", "secondary", k="ESC"), btn("Retirer et lister les 6 changements", "danger", k="⌘⌫")], w=680,
                 info=t("↵ ne retire jamais.", size=12, color=C.text2, lh=17))


def s_share():
    return section(
        "Partage",
        "Un dossier, des clés. Partager avec son associé, c'est chiffrer un dossier pour sa clé publique : rien d'autre. L'application "
        "montre qui peut lire quoi, fait vérifier l'empreinte avant d'ajouter quelqu'un, et dit la vérité quand on retire quelqu'un.",
        [scr("13 Un dossier et ses personnes", win(share_base()),
             "Choisir un dossier dans la barre latérale sans ouvrir d'entrée montre le dossier lui-même : le violet est sur lui, puisque "
             "c'est lui qu'on regarde. Deux personnes, deux clés, leur empreinte courte et la date où elle a été vérifiée. Dessous, trois "
             "phrases sur ce que « partagé » veut dire vraiment avec pass, y compris ses limites.",
             tags=("ensuite",)),
         scr("14 Ajouter une personne", win(over(share_base(), add_person_sheet(), 680, y=44)),
             "⌘⇧A, trois étapes : importer la clé publique (fichier, presse-papiers ou serveur de clés), vérifier l'empreinte, re-chiffrer. "
             "L'étape du milieu est la seule qui protège d'une fausse clé : l'empreinte est le plus gros texte de l'écran et le bouton "
             "reste éteint tant que la case n'est pas cochée. Le bouton annonce le travail exact : combien d'entrées, pour combien de clés.",
             tags=("ensuite",)),
         scr("15 Retirer une personne", win(over(share_base(3), remove_person_sheet(), 680, y=70)),
             "⌘⌫ sur une personne. On ne laisse pas croire que retirer une clé reprend ce qui a été lu : le bandeau le dit d'abord, la liste "
             "des mots de passe à changer vient ensuite, déjà cochée. Le retrait et la liste de changements partent ensemble, et Santé "
             "suit l'avancement. Même règle que pour supprimer : ⌘⌫ confirme, ↵ ne fait rien.",
             tags=("ensuite",))])


# ================================================================ 5. santé
def wide(head, body, foot_=None, side=None):
    """Une vue qui prend la place de la liste et du détail (Santé, Synchronisation)."""
    return h([side, v([v([head] + body, w="fill", h=BODY, clip=True), foot_ or foot()], w=W - SB)], w=W, h=CH, name="contenu")


def wide_head(kicker, title, right=None, sub=None):
    return v([h([v([lab(kicker), t(title, size=24, weight=600, lh=30, ls="-1%"), sub and t(sub, size=13, color=C.text2, lh=19)], gap=2), grow(),
                 right], gap=12, pad=[18, 24, 16, 28], w="fill", align="max"), hr(C.ink)], w="fill")


def group_label(text, right=None):
    return v([h([lab(text, color=C.ink), grow(), right], pad=[14, 24, 7, 28], w="fill", align="center"), hr()], w="fill")


def health_row(sev, title, text, action, sel=False, k=None):
    fg = C.on_accent if sel else C.ink
    fg2 = C.on_accent if sel else C.text2
    sq = rect(10, 10, stroke=fg) if sev == "tip" else rect(10, 10, fill={"crit": C.danger, "todo": C.warn}[sev])
    return v([h([sq, v([t(title, size=14.5, weight=600, color=fg, lh=20), t(text, size=13, color=fg2, lh=18, grow=True)], gap=2, w="fill"),
                 btn(action, "primary" if sel else "secondary", k=k, size="s")], gap=16, pad=[11, 24, 11, 28], w="fill", align="center",
                fill=C.accent if sel else None), hr()], w="fill")


def ok_row(ico, title, detail, action=None, muted=False):
    return v([h([icon(ico, color=C.text2 if muted else C.ink), t(title, size=13.5, lh=19, color=C.text2 if muted else C.ink), grow(), lab(detail),
                 action], gap=12, pad=[9, 24, 9, 28], w="fill", align="center"), hr()], w="fill")


def health_window():
    head = wide_head("santé du coffre", "6 points à regarder.", sub="Analyse d'aujourd'hui à 14:02. Tout est déchiffré en mémoire, rien n'est écrit ni envoyé.",
                     right=btn("Relancer l'analyse", "secondary", k="⌘R", size="s"))
    body = [group_label("à faire · du plus grave au plus léger", h([rect(8, 8, fill=C.danger), lab("grave"), gap(6), rect(8, 8, fill=C.warn), lab("à faire"), gap(6),
                                                                    rect(8, 8, stroke=C.ink), lab("conseil")], gap=6, align="center")),
            health_row("crit", "Ta clé n'a pas de sauvegarde",
                       "Elle n'existe que sur ce Mac. S'il casse ou disparaît, les 23 entrées sont perdues pour de bon.",
                       "Sauvegarder la clé", sel=True, k="↵"),
            health_row("todo", "3 changements ne sont pas envoyés",
                       "Anthony ne les voit pas encore. Dernier envoi réussi : hier à 18:20.", "Envoyer maintenant"),
            health_row("todo", "3 entrées partagent le même mot de passe",
                       "mindlet/gitlab, perso/github et clients/gitea-atelier. Si l'un fuit, les trois tombent.", "Voir les 3"),
            health_row("todo", "2 mots de passe sont faibles",
                       "clients/wifi-bureau (8 caractères) et perso/free-mobile (un mot du dictionnaire).", "Voir les 2"),
            health_row("tip", "5 comptes n'ont pas de code 2FA",
                       "Dont banque/qonto et mindlet/gitlab. Chjave ne sait pas si le site le propose : à toi de vérifier.", "Voir les 5"),
            health_row("tip", "4 mots de passe ont plus de deux ans",
                       "Le plus ancien : perso/impots, inchangé depuis mars 2023. Utile seulement s'il est aussi faible ou partagé.", "Voir les 4"),
            group_label("le reste"),
            ok_row("check", "Les 23 entrées se déchiffrent avec ta clé", "vérifié à 14:02"),
            ok_row("check", "La clé d'Anthony est valide", "sans expiration"),
            ok_row("info", "Fuites connues : contrôle désactivé", "demande d'interroger un service en ligne",
                   h([lab("réglages", color=C.ink), key("⌘,")], gap=6, align="center"), muted=True)]
    return win(wide(head, body, side=sidebar("Santé", sync="ahead"),
                    foot_=foot([("↑↓", "parcourir"), ("↵", "faire ce que dit la ligne"), ("⌘R", "relancer l'analyse")])))


def s_health():
    return section(
        "Santé",
        "Un seul écran qui répond à « est-ce que tout va bien ? ». Chaque ligne est un problème dit en français, avec ses entrées "
        "nommées et le bouton qui le règle. Pas de note sur 100 : une liste qui se vide.",
        [scr("16 Tableau de bord", health_window(),
             "Santé dans la barre latérale porte le nombre de points ouverts, en Signal. Les lignes sont triées par gravité, pas par "
             "catégorie : la clé sans sauvegarde passe avant tout, parce que c'est la seule façon de tout perdre. ↵ fait ce que dit la "
             "ligne choisie. Les mots de passe « anciens » sont un simple conseil : changer un bon mot de passe sans raison n'apporte "
             "rien. Ce qui n'est pas vérifié est écrit aussi : le contrôle des fuites demande d'interroger un service extérieur, il "
             "est donc éteint par défaut.",
             tags=("ensuite",))])


# ================================================================ 6. synchronisation
def log_row(time, way, ini, text, commit, sel=False, pending=False):
    fg = C.on_accent if sel else C.ink
    fg2 = C.on_accent if sel else C.text2
    if pending:
        sign = h([rect(8, 8, stroke=fg), lab("en attente", color=fg)], gap=8, w=104, align="center")
    else:
        sign = h([icon("import" if way == "in" else "export", size=14, color=fg), lab("reçu" if way == "in" else "envoyé", color=fg)], gap=6, w=104,
                 align="center")
    return v([h([mono(time, size=12, color=fg2, lh=18, w=44), sign, avatar(ini, 20, solid=(ini == "MG")), t(text, size=13.5, color=fg, lh=19, grow=True),
                 mono(commit, size=11, color=fg2, lh=16)], gap=12, pad=[9, 24, 9, 28], w="fill", align="center", fill=C.accent if sel else None),
              hr()], w="fill")


def info_strip(cells):
    ws = [300, 120, "fill", "fill"]
    return v([h([v([lab(k), node], gap=4, w=ws[i]) for i, (k, node) in enumerate(cells)], gap=24, pad=[12, 24, 14, 28], w="fill", align="min",
                fill=C.surface), hr()], w="fill")


LOG_TODAY = [("11:15", "in", "AM", "Anthony a changé le mot de passe de mindlet/ovh", "9c1e7b2")]
LOG_OLD = [("18:20", "out", "MG", "Tu as modifié l'adresse de mindlet/stripe", "77d4a10"),
           ("16:02", "in", "AM", "Anthony a ajouté une note à clients/atelier-wordpress", "b3f8e55"),
           ("09:47", "in", "AM", "Anthony a restauré la version 2 de clients/garage-google", "2a6c0d9")]
LOG_MINE = [("13:12", "out", "MG", "Tu as créé mindlet/notion", "5d0a3f8"),
            ("11:48", "out", "MG", "Tu as ajouté un code 2FA à mindlet/gitlab", "c08b7e3"),
            ("11:20", "out", "MG", "Tu as complété les notes de mindlet/ovh", "41aa9f6")]
REPO = "github.com/exemple/coffre"


def sync_window(offline=False):
    val = lambda s: t(s, size=13, lh=18, grow=True)
    if offline:
        head = wide_head("synchronisation", "Hors ligne depuis 13:38.",
                         sub="Le coffre est sur ce Mac : tout reste lisible et modifiable. Les changements partiront seuls, dans l'ordre.",
                         right=btn("Réessayer", "secondary", k="⌘S", size="s"))
        strip = info_strip([("dépôt", mono(REPO, size=12, lh=18)), ("branche", mono("main", size=12, lh=18)),
                            ("à envoyer", val("3 changements")), ("dernier contact", val("aujourd'hui à 13:38"))])
        body = [strip, group_label("en attente d'envoi · 3")]
        body += [log_row(tm, w_, i, tx, "", sel=(n == 0), pending=True) for n, (tm, w_, i, tx, _) in
                 enumerate([("13:58", "out", "MG", "Tu as créé mindlet/notion", ""), ("13:52", "out", "MG", "Tu as ajouté un code 2FA à mindlet/gitlab", ""),
                            ("13:44", "out", "MG", "Tu as complété les notes de mindlet/ovh", "")])]
        body += [group_label("aujourd'hui · vendredi 4 décembre")] + [log_row(*r) for r in LOG_TODAY]
        body += [group_label("hier · jeudi 3 décembre")] + [log_row(*r) for r in LOG_OLD]
        keys_ = [("↑↓", "parcourir"), ("↵", "ouvrir l'entrée"), ("⌘S", "réessayer")]
    else:
        head = wide_head("synchronisation", "Tout est à jour.",
                         sub="Dernier échange il y a 2 min. Chjave envoie après chaque modification et relève le dépôt toutes les 5 min.",
                         right=btn("Synchroniser", "secondary", k="⌘S", size="s"))
        strip = info_strip([("dépôt", mono(REPO, size=12, lh=18)), ("branche", mono("main", size=12, lh=18)),
                            ("à envoyer", val("rien")), ("à recevoir", val("rien"))])
        rows = LOG_MINE + LOG_TODAY
        rows = [("14:00", "in", "AM", "Anthony a modifié les notes de clients/gitea-atelier", "e02d6b1")] + rows
        body = [strip, group_label("aujourd'hui · vendredi 4 décembre")] + [log_row(*r, sel=(n == 0)) for n, r in enumerate(rows)]
        body += [group_label("hier · jeudi 3 décembre")] + [log_row(*r) for r in LOG_OLD]
        body += [group_label("jeudi 12 novembre"), log_row("09:14", "in", "AM", "Anthony a changé le mot de passe de mindlet/github", "a3f9c1e")]
        keys_ = [("↑↓", "parcourir"), ("↵", "ouvrir l'entrée"), ("⌘Y", "son historique"), ("⌘S", "synchroniser")]
    return win(wide(head, body, side=sidebar("Synchro", sync="offline" if offline else "ok"), foot_=foot(keys_)))


def choice_cell(on, who, when, value, w="fill"):
    radio = h([on and rect(8, 8, fill=C.on_inv)], w=16, h=16, fill=C.inv if on else None, stroke=C.ink, align="center", justify="center")
    return h([radio, v([value, lab(f"{who} · {when}", color=C.ink if on else C.text2)], gap=4, w="fill")], gap=12, pad=[12, 14, 12, 14], w=w,
             align="min", stroke=C.ink if on else C.line, sw=2 if on else 1, fill=C.bg if on else None)


def conflict_sheet():
    row = lambda label, a, b: h([lab(label, w=104), a, b], gap=12, w="fill", align="center")
    same = lambda label, value: h([lab(label, w=104), t(value, size=13.5, lh=19, grow=True), lab("identique")], gap=12, w="fill", align="center",
                                  pad=[2, 0, 2, 0])
    dots = lambda: h([secret_dots(14), grow(), h([icon("eye", color=C.text2), key("⌘R")], gap=6, align="center")], w="fill", align="center")
    body = [t("Anthony et toi avez modifié cette entrée chacun de votre côté. Un fichier chiffré ne se fusionne pas tout seul : dis, champ par "
              "champ, ce qui est vrai sur le site. Ce que tu écartes reste dans l'historique.", size=14, lh=21, grow=True),
            v([h([lab("", w=104), h([avatar("MG", 20, solid=True), lab("la tienne", color=C.ink)], gap=8, w="fill", align="center"),
                  h([avatar("AM", 20), lab("celle d'anthony", color=C.ink)], gap=8, w="fill", align="center")], gap=12, w="fill", align="center"),
               row("mot de passe", choice_cell(True, "toi", "aujourd'hui 13:40", dots()), choice_cell(False, "anthony", "aujourd'hui 11:15", dots())),
               row("code 2fa", choice_cell(False, "toi", "aujourd'hui 13:40", t("Aucun", size=13.5, lh=19, color=C.text2)),
                   choice_cell(True, "anthony", "aujourd'hui 11:15", t("Ajouté : OVH, 6 chiffres", size=13.5, lh=19))),
               hr(), same("identifiant", "mindlet-admin"), same("adresse", "ovh.com"), same("notes", "Identifiant client OVH. Le domaine…")],
              gap=10, w="fill")]
    return sheet("conflit · mindlet/ovh", "Deux versions du même mot de passe.", body,
                 [btn("Plus tard", "secondary", k="ESC"), btn("Enregistrer ce choix et l'envoyer", k="⌘↵")], w=800,
                 info=keys([("↑↓", "champ"), ("← →", "version")]))


def conflict_window():
    e = BY["mindlet/ovh"]
    base = app(sidebar("Tout", sync="conflict"), list_all(e.path), detail(e, code="117 046"))
    return win(over(base, conflict_sheet(), 800, y=92))


def s_sync():
    return section(
        "Synchronisation",
        "pass fait le commit mais pas l'envoi : ici l'envoi est automatique, et son état est toujours au pied de la barre latérale. "
        "Derrière ce pied, un journal lisible : qui a changé quoi, reçu ou envoyé. Git reste sous le capot, les mots sont ceux de tous les jours.",
        [scr("17 État et journal", sync_window(),
             "Un clic sur le pied de la barre latérale, ou ⌘J (⌘S synchronise tout de suite, d'où qu'on soit). En haut l'état en une phrase, puis le dépôt et ce qui attend. Dessous, "
             "le journal : une ligne par modification, écrite comme une phrase, avec l'heure, le sens (reçu, envoyé) et l'auteur. "
             "↵ ouvre l'entrée concernée. Le numéro de commit est là, discret, pour qui veut aller voir dans Git.",
             tags=("proto",),
             sys_="Les règles d'interface d'Apple déconseillent de mettre une information critique en bas d'une barre latérale (une fenêtre "
                  "peut dépasser de l'écran). Le pied ne fait donc que rappeler l'état : hors ligne et conflit s'annoncent aussi en haut."),
         scr("18 Hors ligne", sync_window(offline=True),
             "Rien n'est bloqué : le coffre est local, on lit, on copie, on modifie. L'écran dit depuis quand, combien de changements "
             "attendent et lesquels, et qu'ils partiront seuls. Le point du pied passe en Signal ; ⌘S devient « Réessayer ».",
             tags=("proto",)),
         scr("19 Conflit", conflict_window(),
             "Anthony et Mehdi ont changé la même entrée. La fenêtre flottante propose « la mienne » ou « l'autre » ; ici, on compare : "
             "on choisit champ par champ, parce que le bon résultat est souvent un mélange (mon mot de passe, son code 2FA). Les champs "
             "identiques sont repliés. Les secrets restent masqués, ⌘R les montre côte à côte. Rien n'est perdu : la version écartée "
             "rejoint l'historique.",
             tags=("ensuite",))])


# ================================================================ 7. arriver
OW = 300      # colonne des étapes


def option(on, title, text, extra=None, right=None, disabled=False):
    """Un choix parmi plusieurs : le choisi a un bord encre épais et un bouton plein."""
    radio = h([on and rect(8, 8, fill=C.on_inv)], w=16, h=16, fill=C.inv if on else None, stroke=C.text3 if disabled else C.ink, align="center",
              justify="center")
    col = C.text2 if disabled else C.ink
    return h([radio, v([h([t(title, size=14.5, weight=600, color=col, lh=20), right], gap=10, align="center"),
                        text and t(text, size=13, color=C.text2, lh=19, grow=True), extra], gap=4, w="fill")], gap=14, pad=[14, 16, 14, 16], w="fill",
             align="min", stroke=C.ink if on else C.line, sw=2 if on else 1, fill=C.bg if on else None)


def found(title, sub):
    return h([icon("check", size=14), t(title, size=13.5, lh=19), lab(sub)], gap=8, align="center")


def onboard(step, kicker, title, text, body, buttons, results=(), left_btn=None, keys_=None):
    names = ["Le coffre", "La clé", "La sauvegarde", "Le Mac"]
    rows = []
    for i, n in enumerate(names):
        on, done = i == step, i < step
        badge = (h([icon("check", size=12, color=C.ink)], w=20, h=20, stroke=C.ink, align="center", justify="center") if done else
                 h([t(str(i + 1), size=10, weight=600, fam=MONO, color=C.on_accent if on else C.text2, lh=14)], w=20, h=20,
                   fill=None, stroke=C.on_accent if on else C.text3, align="center", justify="center"))
        sub = results[i] if i < len(results) else None
        rows.append(h([badge, v([t(n, size=14, weight=600 if (on or done) else 400, color=C.on_accent if on else (C.ink if done else C.text2), lh=20),
                                 sub and lab(sub, color=C.on_accent if on else C.text2)], gap=2)], gap=12, pad=[12, 16, 12, 24], w="fill", align="min",
                      fill=C.accent if on else None))
    left = v([h([mark(14), t("Chjave", size=15, weight=600, lh=20)], gap=10, pad=[24, 24, 8, 24], align="center"),
              h([lab(f"premier lancement · {step + 1} sur 4")], pad=[0, 24, 16, 24]), hr()] + rows +
             [vgrow(), v([t("Tu peux fermer cette fenêtre : Chjave reprendra à la même étape.", size=12, color=C.text2, lh=17, grow=True)],
                         pad=[16, 24, 20, 24], w="fill")], w=OW, h=CH, fill=C.surface, stroke=C.line, sides=(0, 1, 0, 0))
    head = v([lab(kicker), t(title, size=30, weight=600, lh=38, ls="-1.5%"), t(text, size=15, color=C.text2, lh=23, w=640)], gap=8, w="fill")
    foot_ = v([hr(), h([left_btn, keys_, grow(), buttons], gap=10, pad=[14, 56, 14, 56], w="fill", align="center", fill=C.surface)], w="fill")
    right = v([v([head, v(body, gap=12, w="fill")], gap=28, pad=[48, 56, 0, 56], w="fill"), vgrow(), foot_], w=W - OW, h=CH)
    return win(h([left, right], w=W, h=CH), title="Bienvenue dans Chjave")


def ob_store():
    body = [option(True, "Utiliser le coffre trouvé sur ce Mac", None,
                   extra=v([found("~/.password-store", "23 entrées · 4 dossiers"), found("Clé de Mehdi Ghoulam", "A828 3691 723D CDD4 · sans expiration"),
                            found("Dépôt privé sur GitHub", "exemple/coffre · à jour")], gap=6, pad=[6, 0, 0, 0])),
            option(False, "Créer un coffre neuf", "Un dossier vide, une clé, un dépôt Git local. Le dépôt distant se branche plus tard."),
            option(False, "Récupérer un coffre qui existe ailleurs", "Tu as l'adresse d'un dépôt Git : Chjave le copie ici. Il te faudra la clé qui l'ouvre."),
            banner("Dans le dépôt, les noms des entrées (mindlet/github…) sont lisibles en clair. Seul leur contenu est chiffré.", "info")]
    return onboard(0, "ton coffre", "On a trouvé ton coffre.",
                   "Tu utilises déjà pass. Chjave lit les mêmes fichiers : rien à importer, rien à convertir. Tu peux le désinstaller demain "
                   "sans rien perdre.", body, [btn("Utiliser ce coffre", k="↵")], keys_=keys([("↑↓", "choisir")]))


def ob_key():
    body = [option(True, "Mehdi Ghoulam", "mehdi@exemple.fr · A828 3691 723D CDD4 · ed25519 · créée le 14 mars 2025 · sans expiration",
                   right=tag("celle du coffre", color=C.ink)),
            option(False, "Mehdi Ghoulam (ancienne)", "0F21 6D3B 88A0 4C15 · RSA 2048 · expirée en 2023. Elle n'ouvre pas ce coffre.", disabled=True),
            option(False, "Créer une nouvelle clé", "ed25519, protégée par une phrase de passe de six mots que Chjave propose."),
            option(False, "Importer une clé depuis une sauvegarde", "Un fichier .asc, ou la feuille de secours imprimée."),
            h([check(True, "Garder la phrase de passe dans le Trousseau, derrière Touch ID"), grow(), lab("sinon : demandée à chaque déverrouillage")],
              w="fill", align="center", pad=[6, 0, 0, 0])]
    return onboard(1, "ta clé", "Quelle clé ouvre ce coffre ?",
                   "Le coffre est chiffré pour une clé GPG. Sa partie privée ne quitte pas ce Mac, et Chjave ne la copie nulle part.",
                   body, [btn("Continuer", k="↵")], results=["~/.password-store · 23 entrées"], left_btn=btn("Retour", "ghost", k="⌘←"),
                   keys_=keys([("↑↓", "choisir")]))


def ob_backup():
    way = lambda ico, title, text, action, k, state=None: h(
        [icon(ico, size=20), v([t(title, size=14.5, weight=600, lh=20), t(text, size=13, color=C.text2, lh=19, grow=True),
                                state and h([icon("check", size=12), lab(state, color=C.ink)], gap=6, align="center")], gap=4, w="fill"),
         btn(action, "secondary", k=k, size="s")], gap=14, pad=[14, 16, 14, 16], w="fill", align="min", stroke=C.line)
    body = [way("export", "Un fichier chiffré, sur un support à toi", "Clé USB ou disque externe. Illisible sans ta phrase de passe.",
                "Exporter…", "⌘E"),
            way("qr", "Une feuille de secours, à imprimer", "La clé en texte et en QR code, sur une page. À ranger avec les papiers importants.",
                "Imprimer de nouveau", "⌘P", state="imprimée aujourd'hui à 14:06"),
            h([check(True, "J'ai noté ma phrase de passe sur papier, hors de cet ordinateur.")], pad=[6, 0, 0, 0]),
            banner("Sans la clé et sa phrase de passe, personne ne peut rouvrir le coffre. Même pas nous.", "warn")]
    return onboard(2, "ta clé", "Ta clé est-elle à l'abri ?",
                   "C'est la seule façon de tout perdre : la clé doit exister à deux endroits au moins. Chjave retient la date de la dernière "
                   "sauvegarde et te le rappellera dans Santé.", body, [btn("Plus tard", "ghost", k="⌘→"), btn("Continuer", k="↵")],
                   results=["~/.password-store · 23 entrées", "A828 3691 723D CDD4"], left_btn=btn("Retour", "ghost", k="⌘←"))


def keycap(s, w=None):
    return h([t(s, size=15, weight=500, fam=MONO, lh=20)], pad=[10, 14, 10, 14], w=w, stroke=C.ink, fill=C.bg, justify="center")


def ob_mac():
    block = lambda label, title, text, right, state: v(
        [h([v([lab(label), t(title, size=16, weight=600, lh=22), t(text, size=13, color=C.text2, lh=19, grow=True)], gap=4, w="fill"), right], gap=24,
           w="fill", align="center"), hr(), state], gap=12, pad=[16, 18, 14, 18], w="fill", stroke=C.line, fill=C.surface)
    body = [block("raccourci global", "Une touche pour l'ouvrir partout.",
                  "La fenêtre de recherche rapide apparaît par-dessus l'app en cours. Appuie sur une autre combinaison pour la changer.",
                  h([keycap("⌥"), t("+", size=15, color=C.text2), keycap("ESPACE")], gap=8, align="center"),
                  h([icon("check", size=14), t("Libre : aucune autre app ne l'utilise.", size=13, lh=18), grow(),
                     check(True, "Lancer Chjave à l'ouverture de session")], gap=8, w="fill", align="center")),
            block("remplissage automatique", "Remplir sans copier, dans Safari et les apps.",
                  "macOS demande alors le mot de passe à Chjave, après Touch ID. Ça s'active dans Réglages Système : aucune app n'a le droit de "
                  "le faire à ta place.",
                  btn("Ouvrir Réglages Système", "secondary", k="⌘O", ico="ext", size="s"),
                  h([rect(8, 8, stroke=C.ink), t("Pas encore activé. Chjave le verra tout seul.", size=13, lh=18), grow(),
                     mono("Général › Remplissage auto. et mots de passe › Chjave", size=11, color=C.text2, lh=16)], gap=8, w="fill", align="center"))]
    return onboard(3, "ton mac", "Brancher Chjave sur macOS.",
                   "Deux réglages qui changent l'usage de tous les jours. Aucun n'est obligatoire, les deux se modifient ensuite dans Réglages.",
                   body, [btn("Terminer, et essayer ⌥ Espace", k="↵")],
                   results=["~/.password-store · 23 entrées", "A828 3691 723D CDD4", "feuille imprimée le 4 déc."],
                   left_btn=btn("Retour", "ghost", k="⌘←"))


IMPORT_ROWS = [  # (coché, nom, identifiant, 2FA, dossier, état)
    (True, "airbnb", "mehdi@exemple.fr", False, "perso", "nouvelle"),
    (True, "amazon", "mehdi@exemple.fr", True, "perso", "nouvelle"),
    (True, "blablacar", "mehdi@exemple.fr", False, "perso", "nouvelle"),
    (True, "decathlon", "mehdi@exemple.fr", False, "perso", "nouvelle"),
    (True, "doctolib", "mehdi@exemple.fr", True, "perso", "nouvelle"),
    (False, "github", "contact@exemple.fr", True, "mindlet", "déjà au coffre"),
    (True, "leboncoin", "mehdi@exemple.fr", False, "perso", "nouvelle"),
    (True, "linkedin", "mehdi@exemple.fr", True, "perso", "nouvelle"),
    (True, "malt", "contact@exemple.fr", False, "mindlet", "nouvelle"),
    (True, "netflix", "mehdi@exemple.fr", False, "perso", "nouvelle"),
    (False, "qonto", "mehdi", False, "banque", "déjà au coffre"),
    (False, "(sans titre)", "", False, "", "illisible · ligne 37"),
    (True, "urssaf", "compta@exemple.fr", False, "mindlet", "nouvelle"),
    (True, "vinted", "mehdi@exemple.fr", False, "perso", "nouvelle"),
    (True, "welcome-to-the-jungle", "contact@exemple.fr", False, "mindlet", "nouvelle"),
]


def import_window():
    cw = [28, 210, 180, 48, 130]

    def row(i, r):
        on, name, user, otp, folder, state = r
        sel = i == 8
        fg = C.on_accent if sel else (C.ink if on else C.text2)
        fg2 = C.on_accent if sel else C.text2
        chip = h([mono(folder + "/", size=12, weight=500, color=fg, lh=16), icon("down", size=12, color=fg2)], gap=6, pad=[3, 6, 3, 8],
                 stroke=fg if on else C.line, align="center") if folder else None
        return v([h([h([check(on)], w=cw[0]), t(name, size=13.5, weight=500, color=fg, lh=19, w=cw[1]), t(user or "aucun", size=13, color=fg2, lh=19, w=cw[2]),
                     h([otp and tag("2fa", color=fg if (sel or on) else None)], w=cw[3]), h([chip], w=cw[4]), lab(state, color=fg if state == "nouvelle" or sel else C.text2)],
                    gap=12, pad=[7, 24, 7, 24], w="fill", align="center", fill=C.accent if sel else None), hr()], w="fill")

    heads = h([h([], w=cw[0]), lab("nom dans le coffre", w=cw[1]), lab("identifiant", w=cw[2]), lab("2fa", w=cw[3]), lab("ranger dans", w=cw[4]), lab("état")],
              gap=12, pad=[10, 24, 8, 24], w="fill", align="center")
    table = v([heads, hr(C.ink)] + [row(i, r) for i, r in enumerate(IMPORT_ROWS)], w="fill")
    maps = [("Title", "nom"), ("URL", "adresse"), ("Username", "identifiant"), ("Password", "mot de passe"), ("Notes", "notes"), ("OTPAuth", "code 2FA")]
    left = v([lab("source"), segmented(["Apple Mots de passe", "Bitwarden"], 0), gap(6),
              lab("fichier"), mono("~/Downloads/Mots de passe.csv", size=12, weight=500, lh=18),
              h([rect(8, 8, fill=C.warn), lab("41 lignes · en clair sur le disque", color=C.ink)], gap=8, align="center"),
              btn("Choisir un autre fichier", "secondary", k="⌘O", size="s"), gap(6),
              lab("colonnes reconnues"),
              v([h([mono(a, size=12, lh=18, w=84), icon("right", size=12, color=C.text2), t(b, size=13, lh=18)], gap=8, align="center") for a, b in maps], gap=3),
              gap(6), lab("pour obtenir ce fichier"),
              t("Dans Mots de passe : Fichier › Exporter tous les mots de passe vers un fichier.", size=12, color=C.text2, lh=17, grow=True)],
             gap=8, pad=[20, 20, 20, 24], w=OW, h=CH - 61 - 77, fill=C.surface, stroke=C.line, sides=(0, 1, 0, 0))
    head = v([h([v([lab("importer"), t("38 entrées à ranger.", size=24, weight=600, lh=30, ls="-1%")], gap=2), grow(),
                 t("Chjave propose un dossier d'après l'identifiant. Rien n'est écrit tant que tu n'as pas validé.", size=13, color=C.text2, lh=19, w=420,
                   align="right")], gap=12, pad=[14, 24, 14, 24], w="fill", align="max", h=76), hr(C.ink)], w="fill")
    foot_ = v([hr(), h([keys([("↑↓", "parcourir"), ("ESPACE", "cocher"), ("⌘1…4", "changer de dossier")]), grow(),
                        lab("38 à importer · 2 déjà là · 1 illisible", color=C.ink), gap(8),
                        btn("Annuler", "secondary", k="ESC"), btn("Importer 38 entrées", k="⌘↵")], gap=10, pad=[12, 24, 12, 24], w="fill", align="center",
                       fill=C.surface, h=60)], w="fill")
    mid = h([left, v([table], w="fill", h=CH - 61 - 77, clip=True)], w="fill")
    return win(v([head, mid, foot_], w=W, h=CH), title="Importer dans Chjave")


def import_done_sheet():
    line = lambda ico, text, sub: h([icon(ico), t(text, size=14, weight=500, lh=20), grow(), lab(sub)], gap=10, w="fill", align="center")
    body = [v([line("check", "38 entrées créées", "31 dans perso/ · 7 dans mindlet/"), hr(), line("check", "9 codes 2FA repris", "colonne otpauth"), hr(),
               line("info", "2 ignorées, 1 ligne illisible", "voir le détail")], gap=10, pad=[12, 14, 12, 14], w="fill", stroke=C.line, fill=C.surface),
            v([h([icon("warn", size=20, color=C.danger), t("Le fichier CSV est toujours là, en clair.", size=16, weight=600, lh=22)], gap=10, align="center"),
               t("~/Downloads/Mots de passe.csv contient tes 41 mots de passe, lisibles par n'importe quelle app et par quiconque ouvre ce Mac.",
                 size=13.5, lh=20, grow=True),
               h([btn("Supprimer le fichier maintenant", k="↵", ico="trash"), btn("Le montrer dans le Finder", "ghost", k="⌘⇧F")], gap=8, align="center"),
               t("Chjave l'efface sans passer par la corbeille. Une sauvegarde Time Machine ou iCloud peut en garder une copie : pense à elle aussi.",
                 size=12, color=C.text2, lh=17, grow=True)], gap=10, pad=[14, 16, 14, 16], w="fill", stroke=C.danger, sw=2),
            t("Rien n'a été supprimé dans Apple Mots de passe. À toi de voir si tu y laisses ces comptes.", size=12.5, color=C.text2, lh=18, grow=True)]
    return sheet("import terminé", "38 entrées sont dans le coffre.", body, [btn("Fermer", "secondary", k="ESC")], w=640,
                 info=h([dot("ok"), lab("un seul commit, déjà envoyé", color=C.ink)], gap=8, align="center"))


def import_done_window():
    rows = [group_row("perso", 36)] + [entry_row(e) for e in sorted(
        in_folder("perso") + [E("perso", n, u, "", o, "") for _, n, u, o, f, _ in IMPORT_ROWS if f == "perso" and n not in ("github",)],
        key=lambda e: e.name)]
    base = app(sidebar("Tout", counts={"mindlet": 16, "perso": 36}), list_col(list_header("Tout", "61 entrées"), rows), detail(BY["perso/impots"]))
    return win(over(base, import_done_sheet(), 640, y=64))


def s_arrive():
    return section(
        "Arriver",
        "Le premier lancement part de ce qui existe déjà sur le Mac : le coffre, la clé, le dépôt. Quatre étapes, la progression toujours "
        "visible à gauche, avec ce qui a été décidé. Puis l'import, pour ceux qui viennent d'ailleurs.",
        [scr("20 Premier lancement · le coffre", ob_store(),
             "Chjave a cherché ~/.password-store, la clé et le dépôt avant d'afficher quoi que ce soit : le cas courant se règle d'un ↵. "
             "Les deux autres chemins (créer, récupérer) sont dessous, pas dans un menu. C'est ici qu'on dit, une fois, que les noms des "
             "entrées sont lisibles dans le dépôt.",
             tags=("proto",)),
         scr("21 Premier lancement · la clé", ob_key(),
             "Les clés privées du trousseau GPG, celle du coffre déjà choisie. Une clé qui ne peut pas ouvrir le coffre est montrée, "
             "grisée, avec la raison : mieux vaut l'expliquer que la cacher. Créer ou importer restent à portée de flèche.",
             tags=("proto",),
             sys_="Garder la phrase de passe derrière Touch ID passe par le Trousseau de macOS (élément protégé par biométrie). Le détail "
                  "technique avec gpg-agent reste à valider."),
         scr("22 Premier lancement · la sauvegarde", ob_backup(),
             "Le seul moment où l'on insiste. Deux façons simples, dont une sur papier. Chjave ne peut pas vérifier qu'une clé USB est "
             "bien rangée : il retient seulement ce qu'il a fait (exporté, imprimé) et quand. « Plus tard » existe, mais Santé le rappellera "
             "en premier.",
             tags=("proto",)),
         scr("23 Premier lancement · le Mac", ob_mac(),
             "Le raccourci s'enregistre en l'appuyant, et Chjave dit tout de suite s'il est libre. Le remplissage automatique ne peut "
             "être activé que par l'utilisateur, dans Réglages Système : le bouton y mène, le chemin est écrit, et l'état se met à jour seul.",
             tags=("proto",),
             sys_="Chemin vérifié sur l'aide d'Apple : Réglages Système › Général › Remplissage auto. et mots de passe. Voir l'écran 29."),
         scr("24 Importer · aperçu et rangement", import_window(),
             "Fichier › Importer (⌘⇧I). On choisit la source et le fichier CSV ; Chjave montre ce qu'il a compris, colonne par colonne, "
             "puis chaque ligne avec le dossier proposé. On corrige au clavier : espace coche, ⌘1 à ⌘4 change de dossier. Les doublons "
             "et les lignes illisibles sont visibles et décochés, pas avalés en silence.",
             tags=("ensuite",),
             sys_="Colonnes du CSV d'Apple (Title, URL, Username, Password, Notes, OTPAuth) : confirmées par des témoignages d'utilisateurs, "
                  "pas par une page d'Apple, donc à vérifier sur un export réel. Bitwarden documente les siennes "
                  "(folder, favorite, type, name, notes, fields, reprompt, login_uri, login_username, login_password, login_totp)."),
         scr("25 Importer · résultat", import_done_window(),
             "Le compte rendu tient en trois lignes. Le vrai sujet vient après : le fichier exporté contient tout en clair. C'est le seul "
             "encadré rouge de l'application, et son bouton est sur ↵. Apple donne le même conseil dans son aide : supprimer le fichier "
             "une fois l'import fait.",
             tags=("ensuite",))])


# ================================================================ 8. réglages et système
SW_, SH_, SBW_ = 920, 640, 264


def setting(title, text, control, last=False):
    return v([h([v([t(title, size=14, weight=500, lh=20), text and t(text, size=12.5, color=C.text2, lh=18, grow=True)], gap=2, w="fill"), control],
                gap=24, pad=[13, 0, 13, 0], w="fill", align="center"), not last and hr()], w="fill")


def settings_window(tab, body, sub):
    tabs = [("sliders", "Général"), ("lock", "Sécurité"), ("sync", "Synchronisation"), ("key", "Clés"), ("info", "À propos")]
    hh = SH_ - BAR
    left = v([gap(12)] + [side_row(i, n, key(f"⌘{k + 1}", color=C.text2), "on" if n == tab else None) for k, (i, n) in enumerate(tabs)], w=SBW_, h=hh,
             fill=C.surface, stroke=C.line, sides=(0, 1, 0, 0))
    head = v([h([v([lab("réglages"), t(tab, size=24, weight=600, lh=30, ls="-1%")], gap=2), grow(), lab(sub)], pad=[18, 28, 16, 28], w="fill",
                align="max"), hr(C.ink)], w="fill")
    right = v([head, v(body, pad=[6, 28, 0, 28], w="fill")], w=SW_ - SBW_, h=hh)
    return mac_window("Réglages de Chjave", h([left, right], w=SW_, h=hh), w=SW_, h_=SH_)


def settings_security():
    body = [setting("Verrouiller après", "Sans usage de Chjave. Pour rouvrir, Touch ID ou ton mot de passe de session.",
                    segmented(["1 min", "5 min", "10 min", "1 h"], 2)),
            setting("Verrouiller quand le Mac se met en veille", "Et quand son écran s'éteint ou que sa session se verrouille.", toggle(True)),
            setting("Effacer le presse-papiers après", "La copie est marquée secrète : les historiques de presse-papiers l'ignorent.",
                    segmented(["30 s", "45 s", "90 s"], 1)),
            setting("Masquer un mot de passe révélé après", "Compté à partir du moment où tu l'affiches.", segmented(["10 s", "30 s", "1 min"], 0)),
            setting("Phrase de passe de la clé", "Elle appartient à GnuPG, qui la demande lui-même. Chjave ne la voit jamais et ne la garde jamais.",
                    None, last=True)]
    return settings_window("Sécurité", body, "esc fermer")


def settings_about():
    body = [h([mark(40), v([t("Chjave", size=22, weight=600, lh=28), mono("version 0.1.0 (1) · cœur 0.1.0", size=12, color=C.text2, lh=18)], gap=0),
               grow()], gap=14, pad=[14, 0, 14, 0], w="fill", align="center"),
            hr(),
            setting("Éditeur", "© 2026 SAS Mindlet.", mono("SAS Mindlet", size=12.5, lh=18)),
            setting("Code source", None, h([mono("github.com/exemple/chjave", size=12.5, lh=18), btn("Ouvrir", "secondary", k="⌘O", ico="ext", size="s")], gap=12,
                                           align="center")),
            setting("Licence", "Logiciel libre, sous licence GNU GPL, version 3 ou ultérieure. Tu peux utiliser, étudier, modifier et partager "
                               "Chjave. Qui le partage, modifié ou non, le partage sous la même licence, avec son code source.",
                    btn("Lire la licence", "ghost", size="s")),
            setting("Format", "Celui de pass : un fichier .gpg par entrée, un dépôt Git. Tu peux alterner avec la ligne de commande, ou partir "
                              "demain sans rien perdre.", None),
            setting("Outils trouvés sur ce Mac", None, mono("GnuPG 2.4.7 · Git 2.47.1", size=12.5, color=C.text2, lh=18)),
            setting("Polices", "Inter et JetBrains Mono, sous licence SIL Open Font License.", btn("Lire la licence", "ghost", size="s")),
            setting("Vie privée", "Aucun compte, aucune mesure d'audience. Chjave ne parle qu'à ton dépôt Git.", None, last=True)]
    return settings_window("À propos", body, "esc fermer")


def touchid_dialog():
    """Dessiné par macOS (LocalAuthentication) : même rendu simplifié que sur la planche 01, on ne le restyle pas."""
    pill = lambda s, px: h([t(s, size=13, color="#1D1D1F", lh=18)], pad=[5, px, 5, px], radius=8, fill="#E8E8ED")
    return v([h([icon("touchid", size=32, color="#E5484D")], w=56, h=56, radius=28, fill="#FFFFFF", align="center", justify="center", stroke="#00000014"),
              t("Chjave", size=14, weight=700, color="#1D1D1F", lh=20),
              t("veut déverrouiller tes mots de passe.", size=12, color="#1D1D1F", lh=16, w=200, align="center"),
              t("Touch ID ou mot de passe de session", size=11, color="#6E6E73", lh=15),
              h([pill("Annuler", 22), pill("Mot de passe…", 14)], gap=8)],
             gap=8, pad=[22, 24, 20, 24], w=280, radius=18, fill="#F6F6F6", stroke="#00000022", align="center", effects=shadow(14, 36, "40"))


def locked_window():
    block = v([icon("lock", size=24), gap(4), lab("verrouillé depuis 14:02"), t("Pose ton doigt pour ouvrir.", size=30, weight=600, lh=38, ls="-1.5%"),
               t("Chjave se verrouille après 10 minutes sans usage, et quand le Mac se met en veille. Plus aucun secret n'est en mémoire ; "
                 "la liste elle-même est cachée.", size=14, color=C.text2, lh=21, w=440),
               gap(8), h([btn("Déverrouiller", k="↵", ico="touchid", size="l"), btn("Saisir la phrase de passe", "ghost", k="⌘P")], gap=8, align="center")],
              gap=8, w=460)
    foot_ = h([dot("ok"), lab("synchronisé · il y a 2 min", color=C.ink), lab("· 23 entrées"), grow(), keys([("↵", "déverrouiller"), ("⌘,", "réglages"),
                                                                                                          ("⌘Q", "quitter")])],
              gap=8, pad=[0, 16, 0, 24], h=FOOT, w=W, align="center", fill=C.surface, stroke=C.line, sides=(1, 0, 0, 0))
    base = v([h([block], pad=[0, 0, 0, 120], w=W, h=BODY, align="center"), foot_], w=W, h=CH)
    return win(absolute(W, CH, [at(base, 0, 0), at(touchid_dialog(), 740, 190)]))


# ---- ce que le système dessine : gris neutres, coins du système
def sys_toggle(on=True):
    knob = {"type": "ellipse", "width": 16, "height": 16, "props": {"fill": "#FFFFFF", "stroke": "none"}}
    return h([knob], w=36, h=20, pad=2, radius=10, fill=G4 if on else G3, justify="max" if on else "min", align="center")


def sys_window(title, content, w, h_):
    bar = h([traffic(), grow(), t(title, size=13, weight=600, color=G4, lh=18), grow(), gap(52)], pad=[0, 14, 0, 14], h=38, w="fill", align="center",
            fill=G2)
    return v([bar, content], w=w, h=h_, fill=G1, stroke="#0B0C0F40", radius=12, clip=True, effects=shadow(20, 50, "40"), name=f"système/{title}")


def sys_settings():
    item = lambda s, on=False: h([rect(18, 18, fill=G4 if on else G3, radius=5), t(s, size=13, color=G5, lh=18)], gap=8, pad=[5, 8, 5, 8], w="fill",
                                 align="center", radius=6, fill=G3 if on else None)
    side = v([h([icon("search", size=12, color=G4), t("Rechercher", size=12, color=G4, lh=16)], gap=6, pad=[5, 8, 5, 8], w="fill", radius=6, fill=G1,
                align="center"), gap(6)] +
             [item(s, s == "Général") for s in ["Wi-Fi", "Bluetooth", "Réseau", "Batterie", "Général", "Accessibilité", "Apparence",
                                                 "Confidentialité et sécurité", "Touch ID et mot de passe"]],
             gap=2, pad=10, w=220, h=540 - 38, fill=G2)
    row = lambda left, right, last=False: v([h([left, grow(), right], gap=10, pad=[10, 12, 10, 12], w="fill", align="center"),
                                             not last and h([rect(10, 1, fill=G2, grow_h=True)], pad=[0, 0, 0, 12], w="fill")], w="fill")
    group = lambda rows: v(rows, w="fill", radius=10, fill=G0, stroke=G2, clip=True)
    txt = lambda s_: t(s_, size=13, color=G5, lh=18)
    app_ = lambda node, name: h([node, txt(name)], gap=10, align="center")
    cap = lambda s_: t(s_, size=12, color=G4, lh=16)
    right = v([h([icon("left", size=14, color=G4), icon("right", size=14, color=G3), gap(4),
                  t("Remplissage auto. et mots de passe", size=15, weight=600, color=G5, lh=20)], gap=6, align="center"),
               group([row(txt("Remplir automatiquement les mots de passe et les clés d'accès"), sys_toggle(True), last=True)]),
               v([cap("Remplir automatiquement à partir de :"),
                  group([row(app_(rect(22, 22, fill=G3, radius=6), "Mots de passe"), sys_toggle(True)),
                         row(app_(app_icon(22), "Chjave"),
                             sys_toggle(True), last=True)])], gap=6, w="fill"),
               v([cap("Codes de validation"),
                  group([row(txt("Configurer les codes dans"), h([t("Chjave", size=13, color=G4, lh=18), icon("down", size=12, color=G4)], gap=4,
                                                                  align="center"), last=True)])], gap=6, w="fill")],
              gap=16, pad=[18, 22, 18, 22], w="fill")
    return sys_window("Réglages Système", h([side, right], w=760, h=540 - 38), 760, 540)


SAF_W, SAF_H = 1040, 640


def safari_chrome(url):
    g = lambda w: rect(w, 14, fill=G3, radius=4)
    return h([traffic(), gap(10), g(18), g(14), g(14), grow(),
              h([icon("lock", size=12, color=G4), t(url, size=12, color=G5, lh=16)], gap=6, pad=[6, 80, 6, 80], radius=8, fill=G0, align="center"),
              grow(), g(16), g(16), g(16)], gap=10, pad=[0, 14, 0, 14], h=52, w="fill", align="center", fill=G2)


def login_page(focus_user=True, filled=False):
    inp = lambda on, val=None: h([val and t(val, size=13, color=G5, lh=18)], pad=[0, 10, 0, 10], h=36, w="fill", radius=6, fill=G0, align="center",
                                 stroke=G4 if on else G3, sw=2 if on else 1)
    lbl = lambda s_: t(s_, size=12, color=G4, lh=16)
    return v([{"type": "ellipse", "width": 40, "height": 40, "props": {"fill": G3, "stroke": "none"}}, gap(8),
              t("Connexion", size=20, weight=600, color=G5, lh=28), gap(12),
              v([lbl("Identifiant ou adresse e-mail"), inp(focus_user, filled and "contact@exemple.fr")], gap=6, w="fill"), gap(6),
              v([lbl("Mot de passe"), inp(False, filled and "••••••••••••••••••••")], gap=6, w="fill"), gap(10),
              h([t("Se connecter", size=13, weight=600, color=G0, lh=18)], h=36, w="fill", radius=6, fill=G4, align="center", justify="center")],
             gap=4, w=340, align="center")


def safari_suggest():
    """Ce que Safari affiche sous le champ : la liste vient des identités que l'extension a déclarées au système."""
    row = lambda user, on=False: h([h([icon("key", size=14, color=G4)], w=26, h=26, radius=6, fill=G2, align="center", justify="center"),
                                    v([t(user, size=13, weight=500, color=G5, lh=17), t("github.com · Chjave", size=11, color=G4, lh=15)], gap=0)],
                                   gap=10, pad=[7, 10, 7, 10], w="fill", align="center", radius=7, fill=G2 if on else None)
    menu = v([row("contact@exemple.fr", True), row("mehdi-perso"), h([rect(10, 1, fill=G2, grow_h=True)], pad=[4, 6, 4, 6], w="fill"),
              h([t("Chjave…", size=13, color=G5, lh=17)], pad=[6, 10, 6, 10], w="fill"),
              h([t("Mots de passe…", size=13, color=G5, lh=17)], pad=[6, 10, 6, 10], w="fill")],
             pad=5, w=340, radius=11, fill=G0, stroke=G3, effects=shadow(10, 28, "33"), name="suggestions")
    ph = SAF_H - 52
    page = absolute(SAF_W, ph, [at(rect(SAF_W, ph, fill=G0), 0, 0), at(login_page(), (SAF_W - 340) // 2, 64),
                                at(menu, (SAF_W - 340) // 2, 64 + 162 + 4)])
    return v([safari_chrome("github.com"), page], w=SAF_W, h=SAF_H, fill=G0, stroke="#0B0C0F40", radius=12, clip=True, effects=shadow(20, 50, "40"),
             name="safari")


def chooser():
    """Notre vue, dans la fenêtre que macOS ouvre pour l'extension : mêmes lignes, mêmes touches que la fenêtre flottante."""
    def row(n, folder, name, user, sel=False):
        fg = C.on_accent if sel else C.ink
        fg2 = C.on_accent if sel else C.text2
        return v([h([mono(n, size=11, color=fg2, lh=16), lab(folder, color=fg2, w=72), v([t(name, size=15, weight=600, color=fg, lh=20),
                                                                                           t(user, size=12.5, color=fg2, lh=17)], gap=0), grow(),
                     tag("2fa", color=fg if sel else None), sel and key("↵", color=fg)], gap=14, pad=[10, 20, 10, 20], w="fill", align="center",
                    fill=C.accent if sel else None), hr()], w="fill")
    return v([h([mark(12), lab("remplir sur", color=C.text2), lab("github.com", color=C.ink), grow(), lab("2 comptes sur 23 entrées")], gap=8,
                pad=[14, 20, 14, 20], w="fill", align="center"), hr(C.ink),
              row("01", "mindlet", "github", "contact@exemple.fr", True), row("02", "perso", "github", "mehdi-perso"),
              h([icon("search", color=C.text2), t("Chercher une autre entrée", size=13, color=C.text2, lh=18), grow(), key("⌘F", color=C.text2)], gap=8,
                pad=[12, 20, 12, 20], w="fill", align="center"), hr(),
              h([keys([("↵", "remplir"), ("⌘↵", "remplir, puis copier le code"), ("ESC", "annuler")])], pad=[0, 20, 0, 20], h=FOOT, w="fill",
                align="center", fill=C.surface)], w=600, fill=C.bg, name="notre vue")


def safari_chooser():
    ph = SAF_H - 52
    host = v([chooser()], w=600, radius=12, clip=True, stroke=G3, fill=G0, effects=shadow(18, 44, "55"), name="feuille système")
    page = absolute(SAF_W, ph, [at(rect(SAF_W, ph, fill=G0), 0, 0), at(login_page(), (SAF_W - 340) // 2, 64),
                                at(rect(SAF_W, ph, fill="#0B0C0F33"), 0, 0), at(host, (SAF_W - 600) // 2, 120)])
    return v([safari_chrome("github.com"), page], w=SAF_W, h=SAF_H, fill=G0, stroke="#0B0C0F40", radius=12, clip=True, effects=shadow(20, 50, "40"),
             name="safari")


def s_system():
    return section(
        "Réglages et système",
        "Ce que Chjave règle, et ce que macOS dessine à sa place. Les réglages sont à nous, à angles droits. Touch ID, Réglages Système "
        "et les propositions de Safari sont au système : on les montre tels quels, en gris, pour savoir où notre interface s'arrête.",
        [scr("26 Réglages · Sécurité", settings_security(),
             "⌘, ouvre une fenêtre à part, comme toute app Mac : depuis la fenêtre, le panneau, le menu de la barre et la barre des menus. "
             "Cinq rubriques, ⌘1 à ⌘5. Chaque réglage dit en une ligne ce qu'il protège ; les durées sont des choix fermés, pas des champs "
             "libres. Par défaut : 10 min, 45 s, 10 s. Rien de décoratif : pas de Touch ID à cocher ni de phrase de passe à changer, "
             "elle appartient à GnuPG.", w=SW_, tags=("proto",)),
         scr("27 Réglages · À propos", settings_about(),
             "La version, l'éditeur, le dépôt : ce qu'on cherche avant de confier ses mots de passe à un logiciel. Et deux promesses "
             "vérifiables dans le code : le format est celui de pass, et l'application ne parle à personne d'autre que le dépôt. "
             "La licence du code n'est pas encore décidée : pas de ligne pour elle.",
             w=SW_, tags=("proto",)),
         scr("28 Verrouillé", locked_window(),
             "Après 10 minutes, ou à la mise en veille. La fenêtre ne montre plus rien du coffre, même pas les noms. Un seul geste : le "
             "doigt, ou ↵ pour relancer la demande. La phrase de passe reste possible. Le pied garde l'état de la synchro, qui continue "
             "sans la clé.",
             tags=("proto",),
             sys_="La boîte Touch ID est dessinée par macOS (LocalAuthentication). Le système affiche le nom de l'app puis la raison que "
                  "nous fournissons ; l'aspect exact sous macOS 27 et la formulation française sont à vérifier sur un vrai Mac."),
         scr("29 Réglages Système · activer le remplissage", sys_settings(),
             "Là où l'utilisateur donne à Chjave le droit de remplir. Ce n'est pas notre écran : le premier lancement y conduit et en "
             "revient. On y coche Chjave à côté de Mots de passe ; les deux peuvent rester actifs.",
             w=760, tags=("système",),
             sys_="Vérifié (aide Apple) : Réglages Système › Général › Remplissage auto. et mots de passe, et l'option « Remplir "
                  "automatiquement les mots de passe et les clés d'accès ». À vérifier sous macOS 27 : les libellés de la liste des apps "
                  "et du choix pour les codes de validation ; jusqu'à trois apps peuvent être actives (WWDC24)."),
         scr("30 Safari · la proposition du système", safari_suggest(),
             "Le champ prend le focus, Safari propose les comptes que Chjave a déclarés pour ce site. Un clic ou ↵ : macOS demande le "
             "mot de passe à notre extension, Touch ID passe, le formulaire se remplit. Chjave ne dessine rien ici, il ne fournit que "
             "l'identifiant et le site ; jamais le mot de passe à l'avance.",
             w=SAF_W, tags=("système",),
             sys_="Extension « AutoFill Credential Provider » (ASCredentialProviderViewController, macOS 11 et plus). Les propositions "
                  "viennent des identités déclarées dans ASCredentialIdentityStore : site et identifiant, pas le mot de passe (guide de "
                  "sécurité Apple). Forme exacte du menu sous macOS 27 : à vérifier."),
         scr("31 Safari · notre fenêtre de choix", safari_chooser(),
             "« Chjave… » dans le menu, ou deux comptes pour le même site : macOS ouvre la vue de notre extension. On y retrouve la "
             "fenêtre flottante : mêmes lignes, même violet, mêmes touches. ↵ remplit ; ⌘↵ remplit et garde le code 2FA prêt à coller. "
             "Sur la page suivante, Safari propose le code lui-même.",
             w=SAF_W, tags=("ensuite",),
             sys_="Le cadre arrondi et son ombre sont au système (prepareCredentialList). Les codes de validation passent par "
                  "prepareOneTimeCodeCredentialList et la capacité ProvidesOneTimeCodes (WWDC24) ; leur aspect dans Safari est à vérifier.")])


# ================================================================ planche
def make():
    sections = [s_main(), s_write(), s_history(), s_share(), s_health(), s_sync(), s_arrive(), s_system()]
    return board("02-mac-application", "L'application macOS.",
                 "La fenêtre flottante sert à trouver et copier. Cette fenêtre-ci sert à gérer : ranger, modifier, partager avec son associé, "
                 "remonter l'historique, vérifier la santé du coffre, régler. Tout ce qu'elle montre existe déjà dans `pass`, Git et GPG ; "
                 "elle le rend lisible.", sections, w=3600)


def _one(pattern, scale=1.5):
    b = make()
    tmp = os.environ.get("CHJAVE_TMP", "/tmp")
    for title, node in SCREENS:
        if pattern.lower() in title.lower():
            with theme(LIGHT):
                wrap = v([node], pad=40, fill=BOARD_BG)
            wrap["x"], wrap["y"] = 0, 0
            base = os.path.join(tmp, "ecran-" + title.split(" ")[0])
            doc = _kit._run(wrap, base, scale)
            os.remove(doc)
            print(base + ".png")
    return b


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "--ecran":
        _one(sys.argv[2], float(sys.argv[3]) if len(sys.argv) > 3 else 1.5)
    else:
        build(make(), only=sys.argv[1] if len(sys.argv) > 1 else None)
