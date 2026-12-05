"""Maquettes de Chjave, générées dans FigCraft.

    python3 design/build_mockups.py      → design/chjave.figcraft + design/out/*.png

Tout est calculé à partir d'une unité u = 8 px. Angles droits, filets de 1 px,
deux polices (Inter pour lire, JetBrains Mono pour étiqueter).
Les couleurs sont celles de kit.py (Nuit, Lait, Carte, Grille, Lavande).
"""
import json
import os
import subprocess
import sys

from kit import LAVANDE

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")

# ---------------------------------------------------------------- tokens
U = 8
INK = "#0B0C0F"      # Nuit   : texte, filets forts, bouton plein
PAPER = "#F5F3EC"    # Lait   : fond
CARD = "#ECE8DE"     # Carte  : fond secondaire (pied, en-tête de tableau)
LINE = "#DAD5C8"     # Grille : filets fins
TEXT2 = "#5A5E66"    # texte secondaire, 5,86:1 sur Lait (AA)
ACCENT = LAVANDE     # le violet pastel de kit.py, avec du texte Nuit dessus
SANS, MONO = "Inter", "JetBrains Mono"

W = 640              # largeur de la fenêtre flottante (80 u)
HEAD, ROW, FOOT = 56, 44, 36
PAD = 20


# ---------------------------------------------------------------- briques
def T(x, y, s, size=14, weight=400, fam=SANS, color=INK, w=None, align=None, ls=None, upper=False, lh=None):
    props = {"fontFamily": fam, "fontSize": size, "fontWeight": weight, "fill": color,
             "lineHeight": lh or round(size * 1.45)}
    if ls is not None:
        props["letterSpacing"] = ls
    if upper:
        props["textCase"] = "upper"
    d = {"type": "text", "x": x, "y": y, "text": s, "props": props}
    if w:
        d["width"] = w
        props["textAutoResize"] = "height"
        if align:
            props["textAlign"] = align
    return d


def label(x, y, s, color=TEXT2, w=None, align=None, size=10.5):
    """Étiquette : mono, capitales, espacée. La voix « système » de l'interface."""
    return T(x, y, s, size=size, weight=500, fam=MONO, color=color, w=w, align=align, ls="8%", upper=True, lh=16)


def R(x, y, w, h, fill=None, stroke=None, name=None):
    props = {"fill": fill or "none", "cornerRadius": 0}
    if stroke:
        props.update(stroke=stroke, strokeWeight=1, strokeAlign="inside")
    else:
        props["stroke"] = "none"
    d = {"type": "rectangle", "x": x, "y": y, "width": w, "height": h, "props": props}
    if name:
        d["name"] = name
    return d


def hline(x, y, w, color=LINE):
    return R(x, y, w, 1, fill=color)


def vline(x, y, h, color=LINE):
    return R(x, y, 1, h, fill=color)


def F(x, y, w, h, name, children, fill=PAPER, stroke=INK):
    props = {"fill": fill, "clip": True, "cornerRadius": 0}
    if stroke:
        props.update(stroke=stroke, strokeWeight=1, strokeAlign="inside")
    return {"type": "frame", "x": x, "y": y, "width": w, "height": h, "name": name, "props": props,
            "children": children}


def key(x, y, s, dark=False):
    """Une touche : petit carré bordé. Largeur calculée sur le nombre de caractères."""
    w = max(20, 10 + round(len(s) * 6.6))
    fg, bd = (PAPER, PAPER) if dark else (INK, INK)
    return [R(x, y, w, 18, stroke=bd), T(x, y + 1, s, size=10, weight=500, fam=MONO, color=fg, w=w, align="center", lh=16)], w


def hints(x, y, pairs, dark=False):
    """Une suite « touche + action » pour le pied de fenêtre."""
    out = []
    for k, action in pairs:
        nodes, w = key(x, y, k, dark)
        out += nodes
        x += w + 6
        out.append(label(x, y + 1, action, color=PAPER if dark else TEXT2))
        x += round(len(action) * 7.2) + 18
    return out


def mark(x, y, s=12):
    """Le signe : un C carré qui garde un carré violet. Même grille de 8 unités que kit.mark()."""
    u = s / 8
    return [R(x, y, s, 2 * u, fill=INK), R(x, y + 6 * u, s, 2 * u, fill=INK), R(x, y + 2 * u, 2 * u, 4 * u, fill=INK),
            R(x + 6 * u, y + 2 * u, 2 * u, u, fill=INK), R(x + 6 * u, y + 5 * u, 2 * u, u, fill=INK),
            R(x + 3 * u, y + 3 * u, 2 * u, 2 * u, fill=ACCENT)]


# ---------------------------------------------------------------- la fenêtre
def header(query=None, right="chjave"):
    kids = [R(0, 0, W, HEAD, fill=PAPER)]
    kids.append(T(PAD, 17, "›", size=18, weight=500, fam=MONO, color=INK, lh=22))
    if query:
        kids.append(T(PAD + 22, 16, query, size=17, weight=500, lh=24))
        kids.append(R(PAD + 22 + round(len(query) * 9.3) + 3, 17, 2, 22, fill=INK))   # le curseur
    else:
        kids.append(R(PAD + 22, 17, 2, 22, fill=INK))
        kids.append(T(PAD + 30, 16, "Chercher une entrée", size=17, weight=400, color=TEXT2, lh=24))
    kids += mark(W - PAD - 12, 22)
    kids.append(label(W - PAD - 12 - 130, 20, right, w=120, align="right"))
    kids.append(hline(0, HEAD - 1, W, INK))
    return kids


def rows(entries, selected=None, top=HEAD):
    """Chaque ligne : numéro · dossier · nom · [2FA]. Une seule ligne est sélectionnée."""
    kids = []
    for i, (folder, name, otp) in enumerate(entries):
        y = top + i * ROW
        sel = i == selected
        if sel:
            kids.append(R(0, y, W, ROW, fill=ACCENT))
        sub = INK if sel else TEXT2
        kids.append(label(PAD, y + 14, f"{i + 1:02d}", color=sub))
        kids.append(label(PAD + 36, y + 14, folder, color=sub))
        kids.append(T(PAD + 140, y + 12, name, size=14, weight=600 if sel else 500, lh=20))
        if otp:
            bx = W - PAD - 34 - (34 if sel else 0)
            kids.append(R(bx, y + 13, 34, 18, stroke=INK if sel else LINE))
            kids.append(T(bx, y + 14, "2FA", size=10, weight=500, fam=MONO, color=sub, w=34, align="center", lh=16))
        if sel:
            kids.append(R(W - PAD - 24, y + 13, 24, 18, fill=INK))
            kids.append(T(W - PAD - 24, y + 14, "↵", size=10, weight=500, fam=MONO, color=PAPER, w=24, align="center", lh=16))
        if not sel and i + 1 != selected:
            kids.append(hline(PAD, y + ROW - 1, W - 2 * PAD))
    return kids


def footer(h, pairs, status="synchronisé"):
    y = h - FOOT
    kids = [R(0, y, W, FOOT, fill=CARD), hline(0, y, W, INK)]
    kids += hints(PAD, y + 9, pairs)
    kids.append(R(W - PAD - 6, y + 15, 6, 6, fill=INK))
    kids.append(label(W - PAD - 14 - 150, y + 10, status, w=150, align="right"))
    return kids


ENTRIES = [("mindlet", "github", True), ("mindlet", "ovh", True), ("mindlet", "stripe", True),
           ("mindlet", "apple-developer", True), ("banque", "qonto", False), ("perso", "impots", False),
           ("clients", "wifi-bureau", False)]
PANEL_H = HEAD + 7 * ROW + FOOT          # 400
FOOT_KEYS = [("↵", "copier"), ("⌘↵", "code 2fa"), ("TAB", "détail"), ("ESC", "fermer")]


def screen_search():
    kids = header() + rows(ENTRIES, selected=0) + footer(PANEL_H, FOOT_KEYS)
    return kids


def screen_filter():
    found = [("mindlet", "github", True), ("mindlet", "gitlab", False), ("perso", "github", True),
             ("clients", "gitea-atelier", False)]
    kids = header("git", right="4 / 23") + rows(found, selected=0)
    kids += footer(PANEL_H, FOOT_KEYS)
    return kids


def screen_empty():
    kids = header("zzz", right="0 / 23")
    kids.append(label(PAD, HEAD + 40, "aucune entrée"))
    kids.append(T(PAD, HEAD + 62, "Rien ne correspond à « zzz ».", size=20, weight=500, lh=28))
    kids.append(T(PAD, HEAD + 96, "Vérifie l'orthographe, ou crée l'entrée.", size=14, color=TEXT2, lh=20))
    kids += footer(PANEL_H, [("⌘N", "nouvelle entrée"), ("ESC", "fermer")])
    return kids


def screen_detail():
    kids = [R(0, 0, W, HEAD, fill=PAPER)]
    k, w = key(PAD, 19, "ESC")
    kids += k
    kids.append(label(PAD + w + 12, 20, "mindlet /"))
    kids.append(T(PAD + w + 12 + 78, 16, "github", size=17, weight=600, lh=24))
    kids += mark(W - PAD - 12, 22)
    kids.append(hline(0, HEAD - 1, W, INK))
    fh = 64
    fields = [("mot de passe", "••••••••••••••••••••••••", SANS, 15, "↵"),
              ("identifiant", "contact@exemple.fr", SANS, 15, "⌘U"),
              ("adresse", "github.com", SANS, 15, "⌘O")]
    y = HEAD
    for i, (lab, val, fam, size, k_) in enumerate(fields):
        sel = i == 0
        if sel:
            kids.append(R(0, y, W, fh, fill=ACCENT))
        kids.append(label(PAD, y + 12, lab, color=INK if sel else TEXT2))
        kids.append(T(PAD, y + 31, val, size=size, weight=500, fam=fam, lh=22))
        kn, kw = key(W - PAD - 30, y + 23, k_)
        kids += [dict(n, x=n["x"] + 30 - kw) for n in kn]
        if not sel:
            kids.append(hline(PAD, y + fh - 1, W - 2 * PAD))
        y += fh
    # le code 2FA : la seule grande typo de l'écran
    oh = PANEL_H - FOOT - y
    kids.append(label(PAD, y + 14, "code 2fa"))
    kids.append(T(PAD, y + 36, "482 913", size=34, weight=500, fam=MONO, lh=40, ls="2%"))
    kids.append(label(W - PAD - 160, y + 14, "expire dans 18 s", w=160, align="right"))
    bw = W - 2 * PAD
    kids.append(R(PAD, y + oh - 20, bw, 4, fill=LINE))
    kids.append(R(PAD, y + oh - 20, round(bw * 18 / 30), 4, fill=INK))
    kn, kw = key(W - PAD - 30, y + 46, "⌘↵")
    kids += [dict(n, x=n["x"] + 30 - kw) for n in kn]
    kids += footer(PANEL_H, [("↵", "copier"), ("⌘↵", "code 2fa"), ("⌘E", "modifier"), ("ESC", "retour")])
    return kids


def toast():
    """Après Entrée : la fenêtre se ferme, ce bandeau confirme et compte à rebours."""
    w, h = 360, 72
    kids = [R(0, 0, w, h, fill=INK)]
    kids += [R(PAD, 18, 12, 12, fill=ACCENT)]
    kids.append(label(PAD + 24, 16, "mot de passe copié", color=PAPER))
    kids.append(T(PAD + 24, 36, "mindlet/github · effacé dans 45 s", size=13, color="#B9BCC2", lh=18))
    kids.append(R(0, h - 3, w, 3, fill="#24272E"))
    kids.append(R(0, h - 3, round(w * 0.72), 3, fill=ACCENT))
    return w, h, kids


def menubar():
    w, ih = 280, 36
    items = [("Ouvrir Chjave", "⌥ ESPACE", INK), ("Synchroniser", "⌘S", INK), None,
             ("23 entrées · à jour il y a 2 min", "", TEXT2), None, ("Réglages…", "⌘,", INK), ("Quitter", "⌘Q", INK)]
    kids, y = [], 0
    kids.append(R(0, 0, w, 28, fill=CARD))
    kids += mark(w - PAD - 12, 8)
    kids.append(label(PAD, 6, "barre de menus"))
    kids.append(hline(0, 27, w, INK))
    y = 28
    for it in items:
        if it is None:
            kids.append(hline(0, y + 4, w))
            y += 9
            continue
        name, k_, col = it
        if name == "Ouvrir Chjave":
            kids.append(R(0, y, w, ih, fill=ACCENT))
        kids.append(T(PAD, y + 8, name, size=13, weight=500, color=col, lh=20))
        if k_:
            kids.append(label(w - PAD - 100, y + 10, k_, color=INK if name == "Ouvrir Chjave" else TEXT2, w=100, align="right"))
        y += ih
    return w, y + 4, kids


# ---------------------------------------------------------------- l'architecture
def box(x, y, w, h, title, lines, fill=PAPER, tag=None, tag_fill=None):
    kids = [R(x, y, w, h, fill=fill, stroke=INK), R(x, y, w, 32, fill=CARD, stroke=INK)]
    kids.append(label(x + 12, y + 8, title, color=INK, size=11))
    if tag:
        tw = 14 + round(len(tag) * 7)
        kids.append(R(x + w - tw - 8, y + 7, tw, 18, fill=tag_fill or INK))
        kids.append(T(x + w - tw - 8, y + 8, tag, size=10, weight=500, fam=MONO,
                      color=INK if tag_fill else PAPER, w=tw, align="center", lh=16, upper=True, ls="6%"))
    yy = y + 44
    for head, sub in lines:
        kids.append(T(x + 12, yy, head, size=14, weight=600, lh=20))
        kids.append(T(x + 12, yy + 20, sub, size=12, color=TEXT2, lh=17, w=w - 24))
        yy += 62
    return kids


def arrow(x, y, w, text):
    kids = [R(x, y, w, 1, fill=INK), R(x + w - 6, y - 3, 6, 7, fill=INK)]
    kids.append(label(x + 4, y - 22, text, color=INK, w=w - 12, align="center", size=10))
    return kids


def architecture():
    w, h = 1360, 760
    kids = [label(40, 32, "chjave · architecture · proto du 4 décembre 2026", color=INK, size=11)]
    kids.append(T(40, 56, "Une coquille Swift, un cœur Rust, et les outils qui existent déjà.", size=26, weight=500, lh=34))
    kids.append(hline(40, 108, w - 80, INK))
    top, bh = 150, 440
    bw, gap = 260, 80                       # 4 colonnes + 3 intervalles = 1280
    cols = [40 + i * (bw + gap) for i in range(4)]
    kids += box(cols[0], top, bw, bh, "01 · toi", [
        ("⌥ Espace", "Le raccourci ouvre la fenêtre, où que tu sois."),
        ("Tu tapes trois lettres", "La liste se filtre à chaque frappe."),
        ("Entrée", "Le mot de passe part dans le presse-papiers. La fenêtre se ferme."),
        ("⌘ Entrée", "Pareil, avec le code 2FA."),
    ])
    kids += box(cols[1], top, bw, bh, "02 · app · Swift", [
        ("Fenêtre flottante", "NSPanel + SwiftUI. Ce que tu vois."),
        ("Barre de menus", "MenuBarExtra. L'icône en haut de l'écran."),
        ("Raccourci global", "Écoute ⌥ Espace dans tout le système."),
        ("Presse-papiers secret", "Marque la copie comme secrète, l'efface après 45 s."),
        ("Pont vers le cœur", "Lance le binaire Rust et lit sa réponse en JSON."),
    ], tag="moi", tag_fill=LINE)
    kids += box(cols[2], top, bw, bh, "03 · cœur · Rust", [
        ("store", "Parcourt ~/.password-store et liste les entrées."),
        ("crypto", "Demande à gpg de déchiffrer un fichier."),
        ("entry", "Découpe le texte : mot de passe, champs, otpauth://."),
        ("totp", "Calcule le code à 6 chiffres (RFC 6238)."),
        ("frecency", "Trie par fréquence et récence d'usage."),
        ("sync", "git pull et git push."),
    ], tag="toi", tag_fill=ACCENT)
    kids += box(cols[3], top, bw, bh, "04 · déjà en place", [
        ("gpg + gpg-agent", "Le déchiffrement. On ne le réécrit pas."),
        ("Trousseau macOS", "Garde ta passphrase."),
        ("~/.password-store", "Un fichier .gpg par compte."),
        ("git", "L'historique de chaque changement."),
        ("GitHub privé", "La copie distante, partagée avec Anthony."),
    ])
    ay = top + 200
    kids += arrow(cols[0] + bw, ay, cols[1] - cols[0] - bw, "clavier")
    kids += arrow(cols[1] + bw, ay, cols[2] - cols[1] - bw, "json")
    kids += arrow(cols[2] + bw, ay, cols[3] - cols[2] - bw, "appels")
    # la frontière Swift / Rust, aujourd'hui et demain
    by = top + bh + 32
    kids.append(hline(40, by, w - 80, INK))
    half = (w - 80 - 32) // 2
    kids.append(label(40, by + 20, "la frontière swift ↔ rust · aujourd'hui", color=INK, size=11))
    kids.append(T(40, by + 44, "Le cœur est un petit programme. L'app le lance et lit du JSON.", size=15, weight=500, lh=22, w=half))
    kids.append(T(40, by + 70, "chjave-core list    chjave-core show mindlet/github    chjave-core otp mindlet/github", size=11.5, fam=MONO, color=TEXT2, lh=18, w=half))
    kids.append(T(40, by + 94, "Tu le testes seul dans ton terminal, sans Xcode.", size=13, color=TEXT2, lh=18, w=half))
    x2 = 40 + half + 32
    kids.append(vline(x2 - 16, by + 16, 104))
    kids.append(label(x2, by + 20, "plus tard · iphone", color=INK, size=11))
    kids.append(T(x2, by + 44, "Le même cœur devient une bibliothèque, chargée dans l'app.", size=15, weight=500, lh=22, w=half))
    kids.append(T(x2, by + 70, "UniFFI génère le pont Swift. rPGP remplace gpg, absent sur iOS.", size=13, color=TEXT2, lh=18, w=half))
    kids.append(T(x2, by + 94, "Les modules entry, totp et frecency ne changent pas.", size=13, color=TEXT2, lh=18, w=half))
    return w, h, kids


# ---------------------------------------------------------------- la page
def page():
    cmds = []

    def put(x, y, w, h, name, kids, tag, stroke=INK, fill=PAPER):
        cmds.append({"command": "node.create", "params": label(x, y - 26, f"{name}  ·  {tag}", color=INK)})
        cmds.append({"command": "node.create", "params": F(x, y, w, h, name, kids, fill=fill, stroke=stroke)})

    gap = 80
    put(0, 0, W, PANEL_H, "01 Recherche", screen_search(), "proto")
    put(W + gap, 0, W, PANEL_H, "02 Filtre", screen_filter(), "proto")
    tw, th, tk = toast()
    put(2 * (W + gap), 0, tw, th, "03 Copie confirmée", tk, "proto", stroke=None, fill=INK)
    mw, mh, mk = menubar()
    put(2 * (W + gap), th + 80, mw, mh, "04 Barre de menus", mk, "proto")
    y2 = PANEL_H + 100
    put(0, y2, W, PANEL_H, "05 Détail", screen_detail(), "ensuite")
    put(W + gap, y2, W, PANEL_H, "06 Aucun résultat", screen_empty(), "ensuite")
    return cmds


def run(cmds, name, scale=2):
    os.makedirs(OUT, exist_ok=True)
    script = os.path.join(OUT, f"{name}.script.json")
    doc = os.path.join(HERE, f"{name}.figcraft")
    with open(script, "w") as f:
        json.dump(cmds, f, ensure_ascii=False)
    r = subprocess.run(["figcraft-cli", "run", script, "--out", doc], capture_output=True, text=True)
    errors = [l for l in r.stdout.splitlines() if '"error"' in l or '"ok":false' in l]
    if r.returncode or errors:
        print(r.stdout[-1500:], r.stderr[-1500:], file=sys.stderr)
        sys.exit(1)
    png = os.path.join(OUT, f"{name}.png")
    subprocess.run(["figcraft-cli", "render", doc, "--out", png, "--scale", str(scale)], check=True)
    print(doc, png)


if __name__ == "__main__":
    # Première version des écrans, remplacée par board_mac_panel.py. On garde ce fichier pour architecture(),
    # que build_all.py place sur la page « 05 Architecture » de chjave.figcraft.
    print("Lance plutôt : python3 build_all.py")
