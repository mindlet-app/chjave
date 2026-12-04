"""Planche 01 : la fenêtre flottante macOS (⌥ Espace). Trouver et copier en deux secondes.

C'est une NSPanel sans bordure système : sa forme est à nous, donc angles droits. Seule l'ombre vient de macOS.
"""
import sys

from kit import *

W = 640
PAD = 20


# ---------------------------------------------------------------- briques de la fenêtre
def panel(kids, h_=None, w=W):
    return v(kids, w=w, h=h_, fill=C.bg, stroke=C.ink, clip=True, effects=shadow(10, 28, "26"), name="fenêtre flottante")


def cursor(hh=22):
    return rect(2, hh, fill=C.ink)


def header(query=None, placeholder="Chercher une entrée", right="chjave", scope=None):
    left = [mono("›", 18, weight=500, lh=22)]
    if scope:
        left.append(h([lab(scope + " /", color=C.on_inv)], pad=[3, 7, 3, 7], fill=C.inv))
    if query:
        left += [t(query, size=17, weight=500, lh=24), cursor()]
    else:
        left += [cursor(), t(placeholder, size=17, color=C.text2, lh=24)]
    return [h([h(left, gap=8, align="center"), grow(), lab(right), mark(12)], pad=[0, PAD, 0, PAD], h=56, gap=12,
              align="center", w="fill"), hr(C.ink)]


def title_bar(crumb, name, right=None, back="ESC"):
    """En-tête d'une vue secondaire : la touche pour revenir, le chemin, le nom."""
    return [h([key(back), crumb and lab(crumb), t(name, size=17, weight=600, lh=24), grow(), right, mark(12)],
              pad=[0, PAD, 0, PAD], h=56, gap=10, align="center", w="fill"), hr(C.ink)]


def key_solid(s):
    """La touche de la ligne choisie : les couleurs de la sélection, inversées."""
    return h([t(s, size=10, weight=500, fam=MONO, color=C.accent, lh=14)], pad=[1, 5, 1, 5], fill=C.on_accent)


def hl(name, match, col, size=14, weight=500):
    """Le nom, avec les lettres trouvées soulignées et grasses."""
    if not match or match.lower() not in name.lower():
        return t(name, size=size, weight=weight, color=col, lh=20)
    i = name.lower().index(match.lower())
    parts = [(name[:i], False), (name[i:i + len(match)], True), (name[i + len(match):], False)]
    return h([t(p, size=size, weight=700 if on else weight, color=col, lh=20, under=on) for p, on in parts if p])


def row(i, folder, name, sel=False, otp=False, match=None, meta=None, hint="↵"):
    col = C.on_accent if sel else C.ink
    sub = C.on_accent if sel else C.text2
    return h([lab(f"{i:02d}", color=sub, w=22), lab(folder, color=sub, w=84), hl(name, match, col, weight=600 if sel else 500),
              grow(), meta and lab(meta, color=sub), otp and tag("2fa", color=sub if sel else None), sel and key_solid(hint)],
             h=44, pad=[0, PAD, 0, PAD], gap=12, align="center", w="fill", fill=C.accent if sel else None)


def rows(entries, selected=0, match=None, meta=False):
    out = []
    for i, e in enumerate(entries):
        folder, name, _user, _url, otp, used = e
        out.append(row(i + 1, folder, name, sel=(i == selected), otp=otp, match=match, meta=used if meta else None))
        if i < len(entries) - 1 and i != selected and i + 1 != selected:
            out.append(h([hr()], pad=[0, PAD, 0, PAD], w="fill"))
        elif i < len(entries) - 1:
            out.append(gap(1))
    return out


SYNC = {"ok": ("synchronisé", "ink"), "push": ("3 à envoyer", "accent"), "busy": ("synchronisation…", "accent"),
        "off": ("hors ligne · 3 en attente", "hollow"), "conflict": ("conflit à régler", "danger"),
        "locked": ("verrouillé", "hollow")}


def dot(kind):
    if kind == "hollow":
        return rect(8, 8, stroke=C.ink)
    return rect(8, 8, fill={"ink": C.ink, "accent": C.accent, "danger": C.danger}[kind], stroke=C.ink)


def footer(pairs, sync="ok"):
    label, kind = SYNC[sync]
    return [hr(C.ink), h([keys(pairs), grow(), lab(label), dot(kind)], h=36, pad=[0, PAD, 0, PAD], gap=8, align="center",
                         w="fill", fill=C.surface)]


K_LIST = [("↵", "copier"), ("⌘↵", "code 2fa"), ("TAB", "détail"), ("⌘K", "actions")]
BY_USE = ENTRIES[:7]


# ---------------------------------------------------------------- écrans : trouver
def s_search(sync="ok"):
    return panel(header() + rows(BY_USE, 0, meta=True) + footer(K_LIST, sync))


def s_filter():
    found = [e for e in ENTRIES if "git" in e[1]]
    return panel(header("git", right=f"{len(found)} / {TOTAL}") + rows(found, 0, match="git") + [gap(132)] + footer(K_LIST))


def s_scope():
    found = [e for e in ENTRIES if e[0] == "mindlet"][:5]
    return panel(header("s", scope="mindlet", right=f"1 / 9") + rows([e for e in found if "s" in e[1]][:1] or found[:1], 0, match="s")
                 + [gap(264)] + footer([("↵", "copier"), ("⌘↵", "code 2fa"), ("⌫", "sortir du dossier")]))


def s_numbers():
    """Sélection directe : ⌘1 à ⌘9."""
    out = []
    for i, e in enumerate(BY_USE):
        folder, name, _u, _url, otp, _used = e
        sel = i == 2
        col, sub = (C.on_accent, C.on_accent) if sel else (C.ink, C.text2)
        out.append(h([key_solid(f"⌘{i + 1}") if sel else key(f"⌘{i + 1}"), lab(folder, color=sub, w=84),
                      t(name, size=14, weight=600 if sel else 500, color=col, lh=20), grow(), otp and tag("2fa", color=sub if sel else None)],
                     h=44, pad=[0, PAD, 0, PAD], gap=12, align="center", w="fill", fill=C.accent if sel else None))
        if i < len(BY_USE) - 1 and not sel and i + 1 != 2:
            out.append(h([hr()], pad=[0, PAD, 0, PAD], w="fill"))
        elif i < len(BY_USE) - 1:
            out.append(gap(1))
    return panel(header() + out + footer([("⌘1…9", "copier directement"), ("ESC", "fermer")]))


ISLAND_W = 680


def on_menubar(node, hh, w=ISLAND_W, dark=False, notch=True):
    """Un bout d'écran : la barre de menus, l'encoche au milieu, et l'îlot qui en sort."""
    bar = mac_menubar(w=w, items=("Safari", "Fichier"), dark=dark)
    hole = rect(NOTCH_W, 28, fill=C.island, radius=0)
    items = [(bar, 0, 0)] + ([(hole, (w - NOTCH_W) // 2, 0)] if notch else []) + [(node, (w - node["width"]) // 2, 0)]
    return stack(w, hh, items, fill="#16181D" if dark else "#CFCABC")


def s_island():
    return v([on_menubar(island("mot de passe copié", "mindlet/github", 45), 96),
              on_menubar(island(secs=38), 44),
              on_menubar(island("code 2fa copié", "mindlet/github", 18), 96),
              on_menubar(island("identifiant copié", "mindlet/github · contact@exemple.fr"), 96),
              on_menubar(island("presse-papiers effacé", "Plus rien de secret en mémoire."), 96),
              on_menubar(island(secs=38, notch=0), 44, notch=False)], gap=12)


# ---------------------------------------------------------------- écrans : une entrée
def frow(label, value, k, sel=False, mono_=False, trailing=None):
    col = C.on_accent if sel else C.ink
    sub = C.on_accent if sel else C.text2
    val = t(value, size=15, weight=500, color=col, fam=MONO if mono_ else SANS, lh=22)
    return h([v([lab(label, color=sub), val], gap=4), grow(), trailing, key_solid(k) if sel else key(k)],
             pad=[11, PAD, 11, PAD], gap=12, align="center", w="fill", fill=C.accent if sel else None)


def otp_block(frac=0.6, left="18 s"):
    return v([h([lab("code 2fa"), grow(), lab(f"change dans {left}")], w="fill", align="center"),
              h([otp_code(EXAMPLE_OTP), grow(), key("⌘↵")], w="fill", align="center"),
              progress(frac, w=W - 2 * PAD)], gap=8, pad=[14, PAD, 16, PAD], w="fill")


def s_detail(revealed=False):
    pw = EXAMPLE_PASSWORD if revealed else "•" * 20
    body = [frow("mot de passe", pw, "↵", sel=True, mono_=revealed, trailing=h([key_solid("⌘R") if False else None])),
            frow("identifiant", "contact@exemple.fr", "⌘U"), h([hr()], pad=[0, PAD, 0, PAD], w="fill"),
            frow("adresse", "github.com", "⌘O"), h([hr()], pad=[0, PAD, 0, PAD], w="fill"), otp_block(), hr(),
            h([lab("modifié le 12 nov. par anthony"), grow(), lab("4 versions"), key("⌘Y")], pad=[8, PAD, 8, PAD], gap=10,
              w="fill", align="center")]
    return panel(title_bar("mindlet /", "github", right=h([tag("partagé", color=C.ink), avatar("MG", 20, solid=True), avatar("AM", 20)], gap=6, align="center"))
                 + body + footer([("↵", "copier"), ("⌘R", "masquer" if revealed else "révéler"), ("⌘E", "modifier"), ("⌘K", "actions")]))


def arow(ico, label, k, sel=False, danger=False):
    col = C.on_accent if sel else (C.danger if danger else C.ink)
    return h([icon(ico, color=col), t(label, size=14, weight=600 if sel else 500, color=col, lh=20), grow(),
              key_solid(k) if sel else key(k, color=col)], h=40, pad=[0, PAD, 0, PAD], gap=12, align="center", w="fill",
             fill=C.accent if sel else None)


def s_actions():
    acts = [("copy", "Copier le mot de passe", "↵"), ("shield", "Copier le code 2FA", "⌘↵"), ("user", "Copier l'identifiant", "⌘U"),
            ("ext", "Ouvrir github.com", "⌘O"), None, ("pencil", "Modifier", "⌘E"), ("folder", "Déplacer vers…", "⌘⇧M"),
            ("history", "Voir l'historique", "⌘Y"), ("star", "Ajouter aux favoris", "⌘D"), None, ("trash", "Supprimer", "⌘⌫")]
    body = []
    for i, a in enumerate(acts):
        body.append(hr() if a is None else arow(a[0], a[1], a[2], sel=(i == 1), danger=(a[0] == "trash")))
    return panel(title_bar("actions ·", "mindlet/github") + [gap(6)] + body + [gap(6)]
                 + footer([("↵", "lancer"), ("↑↓", "choisir"), ("ESC", "retour")]))


# ---------------------------------------------------------------- écrans : écrire
def slider(frac, w=360):
    a = round((w - 14) * frac)
    return h([rect(a, 4, fill=C.ink), rect(14, 18, fill=C.ink), rect(w - 14 - a, 4, fill=C.line)], w=w, align="center")


def s_new():
    chips = h([lab("ranger dans")] + [h([lab(f + " /", color=C.on_inv if i == 0 else C.ink)], pad=[3, 7, 3, 7], fill=C.inv if i == 0 else None,
                                        stroke=None if i == 0 else C.line) for i, (f, _n, _s) in enumerate(FOLDERS)], gap=6, align="center")
    pw = v([lab("mot de passe"),
            h([mono(EXAMPLE_PASSWORD, 14, weight=500), grow(), key("⌘G")], pad=[9, 12, 9, 12], gap=8, w="fill", fill=C.surface, stroke=C.line, align="center"),
            h([meter(4, label="très fort · 131 bits"), grow(), lab("⌘G en génère un autre")], w="fill", align="center")], gap=6, w="fill")
    body = v([v([field("nom", "mindlet/notion", focus=True), chips], gap=8, w="fill"),
              h([field("identifiant", "contact@exemple.fr"), field("adresse", "notion.so")], gap=12, w="fill"),
              pw,
              h([btn("Ajouter un code 2FA", "secondary", k="⌘2", ico="shield", size="s"), grow(), lab("lisible par"), avatar("MG", 20, solid=True), avatar("AM", 20)],
                gap=8, w="fill", align="center")], gap=16, pad=PAD, w="fill")
    return panel(title_bar(None, "Nouvelle entrée") + [body] + footer([("⌘↵", "enregistrer"), ("TAB", "champ suivant"), ("ESC", "annuler")]))


def s_gen():
    opt = lambda label, on, hint=None: h([toggle(on), t(label, size=14, lh=20), grow(), hint and lab(hint)], gap=10, w="fill", align="center")
    body = v([h([mono("kT7#vRq9-mZp2!xLw8@c", 20, weight=500, lh=28)], pad=[18, 16, 18, 16], w="fill", fill=C.surface, stroke=C.ink, justify="center"),
              h([meter(4, label="très fort · 131 bits"), grow(), lab("à casser : des milliards d'années")], w="fill", align="center"),
              segmented(["Aléatoire", "Mots", "Code PIN"], 0, w=W - 2 * PAD),
              h([lab("longueur", w=84), slider(0.42, 420), grow(), mono("20", 14, weight=500)], gap=12, w="fill", align="center"),
              v([opt("Chiffres", True, "0-9"), opt("Symboles", True, "!@#-"), opt("Éviter les caractères qui se ressemblent", False, "0 O l 1")], gap=10, w="fill")],
             gap=16, pad=PAD, w="fill")
    return panel(title_bar("nouvelle entrée ·", "Générateur") + [body] + footer([("↵", "utiliser"), ("⌘G", "un autre"), ("←→", "longueur"), ("ESC", "retour")]))


def qr(size=96):
    """Un faux QR code : assez pour dire « QR », sans encoder quoi que ce soit."""
    n, cell = 12, size // 12
    pat = "111111100111 100000101001 101110100110 101110101011 100000100100 111111101010 000000001101 110101110010 011010001011 101101011100 010011010110 111010101101".split()
    return v([h([rect(cell, cell, fill="#0B0C0F" if c == "1" else "#FFFFFF") for c in line]) for line in pat], w=n * cell, name="qr")


def s_otp_add():
    web = v([t("Active l'authentification à deux facteurs", size=14, weight=600, color="#1F2328", lh=20),
             t("Scanne ce QR code avec ton application.", size=12, color="#59636E", lh=17),
             h([qr(96)], pad=10, stroke=C.accent, sw=2, dash=[6, 4], fill="#FFFFFF")], gap=10, pad=16, fill="#FFFFFF", stroke="#D1D9E0", radius=6)
    left = v([lab("ce que chjave voit à l'écran"), web], gap=8)
    right = v([lab("trouvé"), t("GitHub", size=17, weight=600, lh=24), t("contact@exemple.fr", size=13, color=C.text2, lh=18),
               gap(4), otp_code(EXAMPLE_OTP, 28), progress(0.6, w=220), lab("le code se calcule déjà")], gap=6)
    body = v([h([left, right], gap=24, w="fill", align="min"),
              banner("Rien n'est envoyé nulle part : le QR code est lu sur ton écran, ici.", "info")], gap=16, pad=PAD, w="fill")
    return panel(title_bar("mindlet/github ·", "Ajouter un code 2FA") + [body]
                 + footer([("↵", "ajouter à l'entrée"), ("⌘V", "coller une uri otpauth"), ("ESC", "annuler")]))


# ---------------------------------------------------------------- écrans : états
def big_state(label, title, text, actions=None, ico=None, kind_col=None, tw=None):
    return v([ico and icon(ico, size=24, color=kind_col or C.ink), lab(label, color=kind_col or C.text2),
              t(title, size=20, weight=500, lh=28, w=tw or W - 2 * PAD), t(text, size=14, color=C.text2, lh=21, w=tw or W - 2 * PAD - 80),
              actions and h(actions, gap=10, align="center")], gap=10, pad=[36, PAD, 36, PAD], w="fill")


def touchid_dialog():
    """Dessiné par macOS (LocalAuthentication) : on ne le restyle pas."""
    return v([h([icon("touchid", size=32, color="#E5484D")], w=56, h=56, radius=28, fill="#FFFFFF", align="center", justify="center", stroke="#00000014"),
              t("Chjave", size=14, weight=700, color="#1D1D1F", lh=20),
              t("veut déverrouiller tes mots de passe.", size=12, color="#1D1D1F", lh=16, w=200, align="center"),
              t("Touch ID ou mot de passe de session", size=11, color="#6E6E73", lh=15),
              h([h([t("Annuler", size=13, color="#1D1D1F", lh=18)], pad=[5, 22, 5, 22], radius=8, fill="#E8E8ED"),
                 h([t("Mot de passe…", size=13, color="#1D1D1F", lh=18)], pad=[5, 14, 5, 14], radius=8, fill="#E8E8ED")], gap=8)],
             gap=8, pad=[22, 24, 20, 24], w=280, radius=18, fill="#F6F6F6", stroke="#00000022", align="center", effects=shadow(14, 36, "40"))


def s_locked():
    p = panel(header(placeholder="Verrouillé", right="chjave")
              + [big_state("verrouillé depuis 14:02", "Pose ton doigt pour ouvrir.", "Chjave se verrouille après 10 minutes sans usage, et quand le Mac se met en veille.",
                           [btn("Déverrouiller", k="↵", ico="touchid")], ico="lock", tw=280), gap(40)]
              + footer([("↵", "déverrouiller"), ("ESC", "fermer")], "locked"))
    return stack(W + 40, 440, [(p, 0, 0), (touchid_dialog(), 372, 104)], clip=False)


def s_empty():
    return panel(header("zzz", right=f"0 / {TOTAL}")
                 + [big_state("aucune entrée", "Rien ne correspond à « zzz ».", "Vérifie l'orthographe, ou crée l'entrée tout de suite : le nom est déjà rempli.",
                              [btn("Créer « zzz »", k="⌘N", ico="plus")]), gap(80)]
                 + footer([("⌘N", "nouvelle entrée"), ("ESC", "fermer")]))


def s_error():
    return panel(header("github", right=f"2 / {TOTAL}")
                 + [big_state("déchiffrement impossible", "La clé de ce dossier n'est pas sur ce Mac.",
                              "mindlet/github est chiffré pour la clé A828 3691 723D CDD4. Elle est absente du trousseau GPG. Importe-la depuis ta sauvegarde, ou demande à Anthony de te rajouter au dossier.",
                              [btn("Importer ma clé", k="↵", ico="import"), btn("Ouvrir le diagnostic", "secondary", k="⌘D")], ico="warn", kind_col=C.danger), gap(30)]
                 + footer([("↵", "importer"), ("⌘D", "diagnostic"), ("ESC", "fermer")]))


def s_conflict():
    side = lambda who, when, what, sel: v([h([avatar(who, 20, solid=sel), lab(when, color=C.on_accent if sel else C.text2)], gap=8, align="center"),
                                           t(what, size=13, color=C.on_accent if sel else C.ink, lh=18, w=250)], gap=8, pad=14, w="fill", h=92,
                                          fill=C.accent if sel else None, stroke=C.ink)
    body = v([lab("conflit · mindlet/ovh", color=C.danger), t("Deux versions du même mot de passe.", size=20, weight=500, lh=28),
              t("Anthony et toi l'avez changé chacun de votre côté. Choisis celle qui est la bonne sur le site. L'autre reste dans l'historique.", size=14, color=C.text2, lh=21, w=W - 2 * PAD),
              h([side("MG", "toi · aujourd'hui 13:40", "Mot de passe changé. Identifiant inchangé.", True),
                 side("AM", "anthony · aujourd'hui 11:15", "Mot de passe changé. Code 2FA ajouté.", False)], gap=12, w="fill")], gap=10, pad=[24, PAD, 24, PAD], w="fill")
    return panel(title_bar(None, "Synchronisation") + [body] + footer([("↵", "garder la mienne"), ("TAB", "l'autre"), ("⌘↵", "comparer")], "conflict"))


def s_sync_states():
    def strip(sync, text):
        return v([h([lab(text, color=C.ink)], pad=[8, PAD, 8, PAD], w="fill")] + footer([("↵", "copier"), ("⌘S", "synchroniser")], sync), w=W, fill=C.bg, stroke=C.ink)
    return v([strip("ok", "tout est sur github"), strip("busy", "un changement vient d'être fait"), strip("push", "pas encore envoyé (rare : l'envoi est automatique)"),
              strip("off", "pas de réseau : tout reste lisible"), strip("conflict", "deux personnes ont modifié la même entrée")], gap=12)


# ---------------------------------------------------------------- barre de menus
def menubar_icon(state):
    """L'icône de la barre de menus : 18 × 18, monochrome (le système la teinte), une marque par état."""
    base = {"repos": [rect(6, 6, fill="#0B0C0F")], "synchro": [icon("sync", 12, "#0B0C0F")], "attente": [rect(6, 6, fill="#0B0C0F")],
            "verrou": [icon("lock", 12, "#0B0C0F")], "alerte": [t("!", size=11, weight=700, fam=MONO, color="#0B0C0F", lh=12)]}[state]
    box_ = h(base, w=18, h=18, stroke="#0B0C0F", sw=1.5, align="center", justify="center")
    extra = rect(5, 5, fill="#0B0C0F") if state == "attente" else None
    return h([box_, extra], gap=2, align="min")


def s_menubar_icons():
    names = [("repos", "au repos"), ("synchro", "synchro en cours"), ("attente", "à envoyer"), ("verrou", "verrouillé"), ("alerte", "à regarder")]
    return h([v([h([menubar_icon(k)], w=96, h=48, fill="#E9E5D9", align="center", justify="center", stroke=C.line), lab(label)], gap=8, align="center")
              for k, label in names], gap=12)


def mrow(label, k=None, sel=False, sub=None, ico=None):
    col = C.on_accent if sel else C.ink
    return h([ico and icon(ico, color=col), v([t(label, size=13, weight=500, color=col, lh=18), sub and lab(sub, color=C.on_accent if sel else C.text2)], gap=1),
              grow(), k and lab(k, color=C.on_accent if sel else C.text2)], pad=[8, 14, 8, 14], gap=10, align="center", w="fill", fill=C.accent if sel else None)


def s_menubar():
    w = 320
    pop = v([h([mark(12), t("Chjave", size=13, weight=600, lh=18), grow(), lab("synchronisé"), dot("ink")], pad=[10, 14, 10, 14], gap=8, align="center", w="fill", fill=C.surface),
             hr(C.ink), mrow("Chercher une entrée", "⌥ ESPACE", sel=True, ico="search"), mrow("Nouvelle entrée", "⌘N", ico="plus"), mrow("Ouvrir Chjave", "⌘O", ico="ext"),
             hr(), h([lab("récents")], pad=[8, 14, 2, 14], w="fill"),
             mrow("github", "⌘1", sub="mindlet"), mrow("ovh", "⌘2", sub="mindlet"), mrow("stripe", "⌘3", sub="mindlet"),
             hr(), mrow("Synchroniser", "⌘S", ico="sync", sub="à jour il y a 2 min"), mrow("Verrouiller", "⌘L", ico="lock"),
             hr(), mrow("Réglages…", "⌘,"), mrow("Quitter Chjave", "⌘Q")], w=w, fill=C.bg, stroke=C.ink, effects=shadow(10, 28), clip=True)
    bar = mac_menubar(w=560, items=("Safari", "Fichier", "Édition"), right=h([menubar_icon("repos")], pad=[3, 6, 3, 6], fill="#0B0C0F22", radius=4))
    return stack(560, 520, [(bar, 0, 0), (pop, 148, 34)], fill="#D9D5C9")


# ---------------------------------------------------------------- premier lancement
def ob(step, label, title, text, body, primary, secondary=None):
    head = h([lab(f"{step} / 4", color=C.ink), meter(step, 4, w=160), grow(), mark(12)], pad=[0, PAD, 0, PAD], h=48, gap=14, align="center", w="fill")
    content = v([lab(label), t(title, size=24, weight=500, lh=32, ls="-1%", w=W - 2 * PAD), t(text, size=14, color=C.text2, lh=21, w=W - 2 * PAD - 40), gap(4), body],
                gap=10, pad=[24, PAD, 24, PAD], w="fill")
    foot = h([secondary and btn(secondary, "ghost"), grow(), btn(primary, k="↵")], pad=[12, PAD, 12, PAD], gap=10, align="center", w="fill", fill=C.surface)
    return panel([head, hr(C.ink), content, hr(C.ink), foot])


def fact(ico, text, sub=None, ok=True):
    return h([icon("check" if ok else ico, color=C.ink), v([t(text, size=14, weight=500, lh=20), sub and lab(sub)], gap=2)], gap=10, align="min", w="fill")


def s_ob1():
    body = v([fact("folder", "~/.password-store", f"{TOTAL} entrées · 4 dossiers"), fact("key", "Clé de Mehdi Ghoulam", "A828 3691 723D CDD4 · sans expiration"),
              fact("branch", "Dépôt privé sur GitHub", "exemple/coffre · à jour")], gap=12, pad=16, w="fill", fill=C.surface, stroke=C.line)
    return ob(1, "ton coffre", "On a trouvé ton coffre.", "Tu utilises déjà pass. Chjave lit les mêmes fichiers : rien à importer, rien à convertir. Tu peux le désinstaller demain sans rien perdre.",
              body, "Utiliser ce coffre", "En créer un autre")


def s_ob2():
    body = v([fact("import", "Sauvegarde trouvée dans iCloud Drive", "sauvegarde-gpg/cle-privee.asc · 4 déc. 2026"),
              h([check(True), t("J'ai noté ma passphrase sur papier, hors de cet ordinateur.", size=14, lh=20, grow=True)], gap=10, w="fill", align="min"),
              banner("Sans la clé et sa passphrase, personne ne peut rouvrir le coffre. Même pas nous.", "warn")], gap=12, w="fill")
    return ob(2, "ta clé", "Ta clé est-elle à l'abri ?", "Tes mots de passe sont chiffrés pour ta clé GPG. Elle doit exister à deux endroits au moins.", body, "Continuer", "Retour")


def s_ob3():
    cap = lambda s, w=None: h([t(s, size=20, weight=500, fam=MONO, lh=28)], pad=[12, 18, 12, 18], stroke=C.ink, fill=C.bg, w=w, justify="center")
    body = v([h([cap("⌥"), t("+", size=20, color=C.text2, lh=28), cap("ESPACE", 160), grow(), tag("libre", color=C.ink)], gap=12, align="center", pad=16, w="fill", fill=C.surface, stroke=C.line),
              h([toggle(True), t("Lancer Chjave à l'ouverture de session", size=14, lh=20)], gap=10, align="center"),
              h([toggle(True), t("Afficher l'icône dans la barre de menus", size=14, lh=20)], gap=10, align="center")], gap=14, w="fill")
    return ob(3, "ton raccourci", "Une touche pour l'ouvrir partout.", "Appuie sur la combinaison que tu veux. Chjave vérifie qu'aucune autre app ne l'utilise déjà.", body, "Continuer", "Retour")


def s_ob4():
    body = v([h([v([t("Effacer le presse-papiers après", size=14, weight=500, lh=20), lab("copie marquée secrète, hors des historiques")], gap=2), grow(),
                 segmented(["30 s", "45 s", "90 s"], 1, w=186)], gap=12, w="fill", align="center"),
              hr(),
              h([v([t("Coller directement dans l'app en cours", size=14, weight=500, lh=20), lab("⌥↵ · demande l'autorisation accessibilité")], gap=2), grow(), toggle(False)], gap=12, w="fill", align="center"),
              hr(),
              h([v([t("Déverrouiller avec Touch ID", size=14, weight=500, lh=20), lab("au lieu de laisser le coffre toujours ouvert")], gap=2), grow(), toggle(True)], gap=12, w="fill", align="center")],
             gap=12, w="fill")
    return ob(4, "le presse-papiers", "Ce qui est copié ne traîne pas.", "Un mot de passe copié disparaît tout seul. Tu peux aussi ne jamais passer par le presse-papiers.", body, "Terminer · essaie ⌥ Espace", "Retour")


# ---------------------------------------------------------------- mise en situation
def s_context(step):
    """Deux temps : la fenêtre par-dessus Safari, puis l'îlot une fois la fenêtre refermée."""
    done = step == 2
    f = lambda label, val, active=False: v([t(label, size=12, weight=600, color="#1F2328", lh=16),
                                            h([t(val, size=13, color="#1F2328", lh=18)], pad=[6, 10, 6, 10], w=280, radius=6, fill="#FFFFFF",
                                              stroke="#0969DA" if active else "#D1D9E0", sw=2 if active else 1)], gap=6)
    page = v([t("Se connecter à GitHub", size=22, weight=400, color="#1F2328", lh=30), gap(6),
              v([f("Nom d'utilisateur ou adresse e-mail", "contact@exemple.fr"), f("Mot de passe", "•" * 20 if done else " ", True),
                 h([t("Se connecter", size=13, weight=600, color="#FFFFFF", lh=18)], pad=[7, 0, 7, 0], w=280, radius=6, fill="#1F883D", justify="center")],
                gap=14, pad=18, radius=8, fill="#F6F8FA", stroke="#D1D9E0")], gap=10, pad=[56, 0, 0, 0], w="fill", h=560, align="center", fill="#FFFFFF")
    safari = mac_window("github.com/login", page, w=980, h_=600)
    bar = mac_menubar(w=1180, items=("Safari", "Fichier", "Édition", "Présentation"), right=menubar_icon("repos"))
    items = [(bar, 0, 0), (safari, 100, 64)]
    with theme(LIGHT):
        if done:
            isl = island("mot de passe copié", "mindlet/github", 44)
            items.append((isl, (1180 - isl["width"]) // 2, 0))
        else:
            items.append((s_filter(), 270, 210))
    return stack(1180, 700, items, fill="#CFCABC")


# ---------------------------------------------------------------- la planche
def make():
    with theme(LIGHT):
        a = section("Trouver et copier", "Le geste de tous les jours. ⌥ Espace, trois lettres, Entrée. La fenêtre se ferme, le mot de passe est dans le presse-papiers.", [
            screen("01 Ouverture", s_search(), w=W, tags=("proto",),
                   note="La liste est déjà triée par usage : ce que tu ouvres le plus souvent et le plus récemment est en haut. La première ligne est sélectionnée, donc ⌥ Espace puis ↵ suffit pour ton compte le plus utilisé. À droite, la date du dernier usage."),
            screen("02 Filtre", s_filter(), w=W, tags=("proto",),
                   note="Chaque frappe réduit la liste. Les lettres trouvées sont soulignées, pour comprendre pourquoi une ligne est là. Le compteur « 4 / 23 » remplace le nom de l'app : il dit où tu en es."),
            screen("03 Dans un dossier", s_scope(), w=W, tags=("ensuite",),
                   note="Taper « mindlet/ » enferme la recherche dans ce dossier : il devient une pastille. ⌫ sur un champ vide en ressort. Utile quand deux comptes portent le même nom."),
            screen("04 Sans chercher", s_numbers(), w=W, tags=("ensuite",),
                   note="Maintenir ⌘ transforme les numéros en raccourcis. ⌘3 copie la troisième ligne sans même la sélectionner."),
            screen("05 Ce qui vient d'être copié", s_island(), w=ISLAND_W, tags=("proto",),
                   note="La fenêtre s'est fermée : l'îlot sort de l'encoche et dit ce qui est dans le presse-papiers. Après 2,5 secondes il se réduit à deux signes : le carré de Chjave à gauche, un contour qui se vide à droite. Quand le contour est vide, le presse-papiers est effacé et l'îlot le dit avant de rentrer. Pour un code 2FA, le contour suit la durée de vie du code. Dernière ligne : sur un écran sans encoche, l'îlot pend au milieu de la barre de menus.",
                   sys="La copie porte le type « org.nspasteboard.ConcealedType » : les historiques de presse-papiers (Raycast, Maccy, Alfred) l'ignorent."),
        ])
        b = section("Une entrée", "Tab ouvre le détail. Un compte, un fichier : mot de passe, identifiant, adresse et code 2FA sont ensemble.", [
            screen("06 Détail", s_detail(), w=W, tags=("ensuite",),
                   note="Chaque champ porte sa touche. ↵ copie toujours le mot de passe, même ici. Le code 2FA est la seule grande typographie : c'est ce qu'on lit et recopie à la main quand on ne peut pas coller. En haut à droite, qui peut lire cette entrée."),
            screen("07 Mot de passe révélé", s_detail(True), w=W, tags=("ensuite",),
                   note="⌘R révèle, ⌘R masque. Il se re-masque seul après 10 secondes et dès que la fenêtre perd le focus : un mot de passe ne reste pas affiché pendant un partage d'écran."),
            screen("08 Actions", s_actions(), w=W, tags=("ensuite",),
                   note="⌘K liste tout ce qu'on peut faire sur l'entrée, avec la touche directe à droite : on apprend les raccourcis en les voyant. La suppression est en bas, en rouge brique, séparée du reste."),
        ])
        c = section("Écrire", "Créer une entrée sans quitter ce qu'on fait. Le mot de passe est généré avant même qu'on le demande.", [
            screen("09 Nouvelle entrée", s_new(), w=W, tags=("ensuite",),
                   note="⌘N depuis n'importe où. Le nom s'écrit « dossier/compte » ; les dossiers existants sont proposés dessous. Le mot de passe est déjà généré et fort. « Lisible par » montre tout de suite avec qui l'entrée sera partagée, selon le dossier."),
            screen("10 Générateur", s_gen(), w=W, tags=("ensuite",),
                   note="Trois familles : aléatoire, mots (plus facile à dicter), code PIN. La force est donnée en bits et en temps, pas avec un adjectif seul. ←→ change la longueur sans quitter le clavier."),
            screen("11 Ajouter un code 2FA", s_otp_add(), w=W, tags=("ensuite",),
                   note="Le site affiche un QR code : Chjave le lit directement à l'écran, sans téléphone. Le code se calcule aussitôt, ce qui permet de le taper sur le site pour valider l'activation. On peut aussi coller une URI « otpauth:// ».",
                   sys="La première fois, macOS demande l'autorisation « Enregistrement de l'écran »."),
        ])
        d = section("Quand ça ne se passe pas comme prévu", "Chaque état dit ce qui se passe, puis quoi faire. Jamais de message générique.", [
            screen("12 Verrouillé", s_locked(), w=W, tags=("ensuite",),
                   note="Si le verrouillage est activé, ⌥ Espace demande Touch ID avant de montrer quoi que ce soit, même les noms des entrées.",
                   sys="La boîte de dialogue Touch ID est dessinée par macOS (LocalAuthentication). On ne peut ni ne doit la restyler."),
            screen("13 Aucun résultat", s_empty(), w=W, tags=("proto",),
                   note="L'impasse devient une action : ⌘N crée l'entrée avec le nom déjà tapé."),
            screen("14 Déchiffrement impossible", s_error(), w=W, tags=("ensuite",),
                   note="C'est l'erreur que Raycast affichait sans explication ce matin. Ici : quelle clé manque, pourquoi, et les deux façons d'en sortir."),
            screen("15 Conflit", s_conflict(), w=W, tags=("ensuite",),
                   note="Deux associés, un même mot de passe changé des deux côtés. On ne montre pas de diff Git : on montre qui, quand, et quoi. Rien n'est perdu, l'autre version reste dans l'historique."),
            screen("16 L'état de la synchro", s_sync_states(), w=W, tags=("proto",),
                   note="Le coin bas droit de la fenêtre dit toujours où en est la copie sur GitHub. L'envoi est automatique après chaque changement : « à envoyer » n'apparaît que si le réseau manque."),
        ])
        e = section("La barre de menus", "Toujours là, en haut de l'écran. Elle sert de voyant et de porte d'entrée de secours.", [
            screen("17 L'icône et ses états", s_menubar_icons(), w=540, tags=("proto",),
                   note="Un carré, comme le signe. Monochrome, parce que macOS teinte lui-même les icônes de la barre selon le fond d'écran. L'état se lit à la forme, pas à la couleur."),
            screen("18 Le menu", s_menubar(), w=560, tags=("proto",),
                   note="Un clic sur l'icône. Les trois derniers comptes utilisés sont à un clic. L'état de la synchro est en haut, la commande pour la forcer en bas.",
                   sys="La barre de menus est celle de macOS. Le menu est une fenêtre à nous (MenuBarExtra, style « window »), donc à angles droits."),
        ])
        f = section("Premier lancement", "Quatre écrans, moins d'une minute. Chjave part de ce qui existe déjà sur le Mac.", [
            screen("19 Le coffre", s_ob1(), w=W, tags=("ensuite",), note="Chjave détecte le password store, la clé et le dépôt. Il ne convertit rien : il lit les mêmes fichiers que pass."),
            screen("20 La clé", s_ob2(), w=W, tags=("ensuite",), note="Le seul moment où on insiste. La perte de la clé est la seule façon de tout perdre : on vérifie la sauvegarde avant d'aller plus loin."),
            screen("21 Le raccourci", s_ob3(), w=W, tags=("ensuite",), note="On enregistre la combinaison en l'appuyant. Chjave dit tout de suite si elle est libre."),
            screen("22 Le presse-papiers", s_ob4(), w=W, tags=("ensuite",), note="Trois réglages de sécurité, expliqués en une ligne chacun, avec un choix par défaut raisonnable."),
        ])
    with theme(DARK):
        d1, d2 = s_search(), s_detail()
        d3 = on_menubar(island("mot de passe copié", "mindlet/github", 45), 96, dark=True)
    with theme(LIGHT):
        g = section("Thème sombre", "Le même système, sur fond Nuit. Chjave suit le réglage de macOS.", [
            screen("23 Ouverture · sombre", d1, w=W, tags=("sombre",), note="Le violet garde son rôle et son contraste (9,6:1 avec le texte). Les filets passent du gris chaud à un gris froid discret."),
            screen("24 Détail · sombre", d2, w=W, tags=("sombre",)),
            screen("25 Îlot · sombre", d3, w=ISLAND_W, tags=("sombre",), note="L'îlot ne change pas : il est noir comme l'encoche, dans les deux thèmes."),
        ])
        hctx = section("En situation", "Ce que tu vois vraiment : la fenêtre par-dessus l'app en cours, puis l'îlot.", [
            screen("26 Pendant : ⌥ Espace, « git »", s_context(1), w=1180, tags=("proto",),
                   note="Tu es sur github.com, le curseur dans le champ mot de passe. ⌥ Espace : la fenêtre arrive par-dessus, au tiers haut de l'écran, sans prendre la place de Safari dans le Dock ni dans ⌘ Tab.",
                   sys="La fenêtre Safari, la barre de menus et les ombres portées sont dessinées par macOS."),
            screen("27 Après : ↵ puis ⌘V", s_context(2), w=1180, tags=("proto",),
                   note="↵ : la fenêtre disparaît, Safari retrouve le focus au même endroit, l'îlot confirme. ⌘V colle. Le compte à rebours continue : dans 41 secondes le presse-papiers sera vide."),
        ])
    return board("01-mac-fenetre-flottante", "La fenêtre flottante.",
                 "⌥ Espace, depuis n'importe quelle app. Trouver un compte et copier son mot de passe ou son code 2FA en deux secondes, sans toucher la souris.",
                 [a, b, c, d, e, f, g, hctx], w=3000)


if __name__ == "__main__":
    build(make(), only=sys.argv[1] if len(sys.argv) > 1 else None)
