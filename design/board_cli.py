"""Planche 03 : la ligne de commande. `chjave` dans un terminal macOS, sombre par défaut, clair aussi.

Chaque écran est une fenêtre de terminal : une pile de lignes de 20 px, chaque ligne une rangée de
segments en JetBrains Mono 13. Un segment a un rôle (commande, texte, atténué, pastille violette…),
jamais une couleur écrite en dur : les couleurs viennent du thème courant.

    term([cmd("chjave otp mindlet/github -c"),
          ok(("b", "code 2FA de mindlet/github copié"), ("d", " · il change dans 16 s"))])
"""
import sys

from kit import *

# ================================================================ la brique « terminal »
CW = 7.8            # avance d'un caractère JetBrains Mono 13 (0,6 em), mesurée sur un rendu
LH = 20             # hauteur d'une ligne
COLS = 106          # largeur du terminal, en colonnes
W = 880             # largeur de la fenêtre : 106 colonnes de 7,8 px + les marges
PAD = [16, 25, 18, 26]


def _style(role):
    """(couleur, graisse, fond, souligné) d'un rôle, dans le thème courant."""
    return {
        "t": (C.ink, 400, None, False),         # texte
        "b": (C.ink, 700, None, False),         # texte fort
        "c": (C.ink, 600, None, False),         # la commande tapée
        "k": (C.ink, 500, None, False),         # une touche, dans un pied
        "d": (C.text2, 400, None, False),       # atténué
        "f": (C.text3, 400, None, False),       # décor : filets d'arbre, traits
        "p": (C.text3, 400, None, False),       # l'invite du shell
        "g": (C.text3, 400, None, False),       # suggestion fantôme
        "u": (C.ink, 700, None, True),          # lettres trouvées par le filtre
        "E": (C.danger, 600, None, False),      # texte d'erreur
        "a": (C.on_accent, 700, C.accent, False),   # pastille violette : ce qui vient d'arriver, tu es ici
        "w": ("#0B0C0F", 700, C.warn, False),       # pastille signal : à regarder
        "x": (C.bg, 700, C.danger, False),          # pastille brique : échec
    }[role]


def _norm(items):
    """Une ligne = des segments. "texte" vaut ("t", "texte"). Les listes imbriquées sont aplaties, pas les couples."""
    if isinstance(items, (str, tuple)):
        items = [items]
    out = []
    for i in items:
        if isinstance(i, list):
            out += _norm(i)
        elif isinstance(i, str):
            if i:
                out.append(("t", i))
        elif i:
            out.append(i)
    return out


def _cols(items):
    return sum(1 if r == "cur" else len(s) for r, s in _norm(items))


def _cell(role, s, on=None):
    if role == "cur":   # le curseur : un bloc plein
        return h([rect(CW, 16, fill=on or C.ink)], w=CW, h=LH, align="center")
    wpx = round(len(s) * CW, 2)
    if not s.strip():   # FigCraft rogne les espaces de fin : un espace est une boîte vide de largeur fixe
        return h([], w=wpx, h=LH)
    col, weight, fill, under = _style(role)
    if on and not fill:
        col = on
    return h([t(s.rstrip(), size=13, weight=weight, color=col, fam=MONO, lh=LH, under=under)], w=wpx, h=LH, fill=fill)


def _line(spec, cols=COLS):
    if spec is None or spec == "" or spec == []:
        return h([], w="fill", h=LH)
    sel = isinstance(spec, dict)
    items = _norm(spec["items"] if sel else spec)
    n = _cols(items)
    if n > cols:
        print(f"!! ligne de {n} colonnes (> {cols}) : {''.join(s for _, s in items)}", file=sys.stderr)
    on = C.on_accent if sel else None
    return h([_cell(r, s, on) for r, s in items], w="fill", h=LH, fill=C.accent if sel else None)


def term(lines, title="mehdi — zsh", dark=True, rows=None, w=W):
    """Une fenêtre de terminal macOS. rows=N : hauteur fixe de N lignes (pour le sélecteur plein écran)."""
    with theme(DARK if dark else LIGHT):
        body = [_line(l) for l in lines]
        if rows and len(body) < rows:
            body += [_line(None) for _ in range(rows - len(body))]
        content = v(body, pad=PAD, w="fill", fill=C.bg)
    return mac_window(title, content, w=w, dark=dark)


# ---------------------------------------------------------------- petits mots du vocabulaire
def cmd(s, host=""):
    return [("p", host + "$ "), ("c", s)]


def prompt():
    return [("p", "$ "), ("cur", "")]


def sel(*items):
    """La ligne sélectionnée : toute la largeur en violet."""
    return {"items": list(items)}


def lr(left, right, cols=COLS):
    """Pousse `right` au bord droit du terminal."""
    left, right = _norm(left), _norm(right)
    return left + [("t", " " * max(1, cols - _cols(left) - _cols(right)))] + right


def ok(*items):
    return [("a", " ✓ "), " "] + list(items)


def warn(*items):
    return [("w", " ! "), " "] + list(items)


def fail(*items):
    return [("x", " ✗ "), " "] + list(items)


def ask(*items, live=False):
    """Une question. live : c'est là que tu es (pastille violette). Sinon elle est passée, donc atténuée."""
    return [("a" if live else "d", " ? "), " "] + list(items)


def more(*items):
    """Ligne de suite, alignée sous le texte d'une ligne à pastille."""
    return ["    "] + list(items)


def rule():
    return [("f", "─" * COLS)]


def keysline(pairs, right=None):
    left = ["  "]
    for i, (k, a) in enumerate(pairs):
        left += [("k", k), ("d", " " + a + ("   " if i < len(pairs) - 1 else ""))]
    return lr(left, right) if right else left


def kv(label, value, indent=2, width=15, role="t"):
    return [" " * indent, ("d", f"{label:<{width}}"), (role, value) if isinstance(value, str) else value]


def gauge(frac, n=20):
    """Barre de progression ou de compte à rebours : un trait fort, puis un trait fin."""
    k = round(n * frac)
    return [("t", "━" * k), ("f", "─" * (n - k))]


SYNCED = [("d", "synchronisé "), ("t", "■"), "  "]

# ================================================================ données (celles du kit, complétées)
# Les 10 entrées du kit, puis 3 de plus pour remplir le sélecteur. Triées par usage.
EXTRA = [("mindlet", "cloudflare", "contact@exemple.fr", "cloudflare.com", True, "24 sept."),
         ("perso", "ameli", "mehdi.g@exemple.fr", "ameli.fr", False, "12 sept."),
         ("mindlet", "figma", "design@exemple.fr", "figma.com", False, "3 sept.")]
# Les 23 entrées, par ordre alphabétique, pour `ls`. (nom, 2FA ?)
TREE = [("banque", False, [("credit-agricole", False), ("paypal", True), ("qonto", False)]),
        ("clients", True, [("gitea-atelier", False), ("matomo-atelier", False), ("ovh-atelier", True), ("sftp-domaine", False),
                           ("wifi-bureau", False), ("wordpress-atelier", False)]),
        ("mindlet", True, [("apple-developer", True), ("cloudflare", True), ("figma", False), ("github", True), ("gitlab", False),
                           ("google-workspace", True), ("heroku", False), ("ovh", True), ("stripe", True)]),
        ("perso", False, [("ameli", False), ("free-mobile", False), ("github", True), ("impots", False), ("notion", False)])]
assert sum(len(e) for _, _, e in TREE) == TOTAL
ME, HIM = PEOPLE[0], PEOPLE[1]
MY_KEY = ME[2].replace("clé ", "")
HIS_KEY = HIM[2].replace("clé ", "")
REMOTE = "github.com/exemple/coffre"
MASK = "•" * 16     # toujours 16 points : le masque ne dit rien de la longueur
CLEAR = "effacé du presse-papiers dans 45 s"


# ================================================================ 1 · le geste principal
def _prow(e, selected=False, q=None):
    folder, name, ident, _, otp, last = e
    path = [("d", folder + "/")]
    i = name.find(q) if q else -1
    if i >= 0:
        path += [("t", name[:i]), ("u", q), ("t", name[i + len(q):])]
    else:
        path += [("b" if selected else "t", name)]
    used = len(folder) + 1 + len(name)
    items = ["  "] + path + [" " * (28 - used), ("d", f"{ident:<26}"), ("d", f"{'2fa' if otp else '':<6}"),
                            ("d", f"{last:>{COLS - 64}}"), "  "]
    return sel(*items) if selected else items


PICK_KEYS = [("↵", "copier"), ("ctrl-o", "code 2fa"), ("tab", "détail"), ("esc", "quitter")]
PICK_ROWS = 18


def s_picker():
    es = ENTRIES + EXTRA
    lines = [lr([("b", "› "), ("cur", ""), ("g", "Chercher une entrée")], [("d", f"{TOTAL} entrées"), "  "]), rule()]
    lines += [_prow(e, i == 0) for i, e in enumerate(es)]
    lines += [["  ", ("d", f"↓ {TOTAL - len(es)} de plus")], rule(), keysline(PICK_KEYS, SYNCED)]
    return term(lines, "mehdi — chjave", rows=PICK_ROWS)


def s_filter():
    hits = [e for e in ENTRIES if "git" in e[1]]
    lines = [lr([("b", "› "), ("t", "git"), ("cur", "")], [("d", f"{len(hits)} / {TOTAL}"), "  "]), rule()]
    lines += [_prow(e, i == 0, "git") for i, e in enumerate(hits)]
    lines += [None] * (PICK_ROWS - 4 - len(hits)) + [rule(), keysline(PICK_KEYS, SYNCED)]
    return term(lines, "mehdi — chjave", rows=PICK_ROWS)


def s_back():
    return term([cmd("chjave"),
                 ok(("b", "mindlet/github copié"), ("d", " · " + CLEAR)),
                 cmd("chjave"),
                 ok(("b", "code 2FA de mindlet/github copié"), ("d", " · il change dans 18 s")),
                 prompt()])


def s_detail():
    def frow(label, value, key, action, selected=False):
        left = ["  ", ("d", f"{label:<16}")] + _norm(value)
        row = lr(left, [("k", key), ("d", " " + action), "  "])
        return sel(*row) if selected else row
    bar = [("b", EXAMPLE_OTP), "   "] + gauge(18 / 30) + [("d", "  change dans 18 s")]
    lines = [lr([("b", "‹ "), ("d", "mindlet/"), ("b", "github")], [("d", "lisible par Mehdi, Anthony"), "  "]), rule(),
             frow("mot de passe", ("b", MASK), "↵", "copier", True),
             frow("identifiant", "contact@exemple.fr", "u", "copier"),
             frow("adresse", "github.com", "o", "ouvrir"),
             frow("code 2fa", bar, "ctrl-o", "copier"),
             None,
             ["  ", ("d", "modifié le 12 nov. par Anthony · 4 versions")]]
    lines += [None] * (PICK_ROWS - 2 - len(lines)) + [rule(), keysline([("↵", "copier"), ("r", "révéler"), ("e", "modifier"),
                                                                       ("esc", "retour")], SYNCED)]
    return term(lines, "mehdi — chjave", dark=False, rows=PICK_ROWS)


# ================================================================ 2 · lire
def _card(reveal=False):
    return [[("b", "mindlet/github")],
            kv("mot de passe", ("b", EXAMPLE_PASSWORD) if reveal else MASK),
            kv("identifiant", "contact@exemple.fr"),
            kv("adresse", "github.com"),
            kv("code 2fa", "oui"),
            kv("lisible par", "Mehdi, Anthony"),
            kv("modifié", "12 nov. 2026 par Anthony")]


def s_show():
    return term([cmd("chjave show mindlet/github")] + _card() +
                [None, ["  ", ("d", "-c copie le mot de passe · --reveal l'affiche · chjave otp donne le code")], None,
                 cmd("chjave show mindlet/github --reveal")] + _card(True) +
                [None, cmd("chjave show mindlet/github --field username"), "contact@exemple.fr", prompt()])


def s_otp():
    return term([cmd("chjave otp mindlet/github"),
                 [("b", EXAMPLE_OTP), "   "] + gauge(18 / 30) + [("d", "  change dans 18 s")],
                 None,
                 cmd("chjave otp mindlet/github -c"),
                 ok(("b", "code 2FA de mindlet/github copié"), ("d", " · il change dans 16 s")),
                 None,
                 cmd("chjave otp perso/impots"),
                 fail(("b", "perso/impots n'a pas de code 2FA.")),
                 more(("d", "Pour en ajouter un : "), "chjave edit perso/impots --otp"),
                 prompt()])


def s_ls():
    lines = [cmd("chjave ls"), [("t", "~/.password-store"), ("d", f" · {TOTAL} entrées")]]
    for fi, (folder, shared, entries) in enumerate(TREE):
        lastf = fi == len(TREE) - 1
        lines.append([("f", "└── " if lastf else "├── "), ("b", folder),
                      ("d", f" · {len(entries)}" + (" · partagé avec Anthony" if shared else ""))])
        for ei, (name, otp) in enumerate(entries):
            laste = ei == len(entries) - 1
            lines.append([("f", ("    " if lastf else "│   ") + ("└── " if laste else "├── ")), ("t", f"{name:<22}"),
                          ("d", "2fa" if otp else "")])
    return term(lines + [prompt()], dark=False)


# ================================================================ 3 · écrire
ENT = "131 bits"     # 20 caractères tirés parmi 94 : 20 × log2(94) = 131,1


def s_add_live():
    return term([cmd("chjave add"),
                 [("b", "Nouvelle entrée")],
                 None,
                 ask(("d", f"{'chemin':<15}"), ("t", "mi"), ("cur", ""), ("g", "ndlet/"), live=True),
                 more(" " * 15, ("d", "mindlet/ est partagé avec Anthony")),
                 more(("f", "identifiant")),
                 more(("f", "adresse")),
                 more(("f", "mot de passe")),
                 more(("f", "code 2fa")),
                 None,
                 keysline([("↵", "suivant"), ("tab", "compléter"), ("↑", "revenir"), ("esc", "annuler")])])


def s_add_done():
    def done(label, *value):
        return [("d", " ✓ "), " ", ("d", f"{label:<15}")] + list(value)
    return term([cmd("chjave add"),
                 [("b", "Nouvelle entrée")],
                 None,
                 done("chemin", "mindlet/sentry"),
                 done("identifiant", "contact@exemple.fr"),
                 done("adresse", "sentry.io"),
                 done("mot de passe", "généré", ("d", f" · 20 caractères · {ENT}")),
                 done("code 2fa", "reconnu", ("d", " · Sentry · 6 chiffres, toutes les 30 s")),
                 None,
                 ok(("b", "mindlet/sentry ajouté"), ("d", " · chiffré pour Mehdi et Anthony · envoyé")),
                 more(("d", "Mot de passe copié · " + CLEAR)),
                 prompt()])


def s_gen():
    return term([cmd("chjave gen"),
                 [("b", "Vq4)hT9-rLm2!xZw7@Ke")],
                 [("d", f"20 caractères · lettres, chiffres, symboles · {ENT}")],
                 None,
                 cmd("chjave gen --words 6"),
                 [("b", "tuile-rapide-orage-maquis-cabane-lune")],
                 [("d", "6 mots parmi 7 776 · 77 bits · facile à dicter")],
                 None,
                 cmd("chjave gen --pin 6"),
                 [("b", "407 215")],
                 [("d", "6 chiffres · 20 bits · pour un code, pas pour un compte")],
                 None,
                 cmd("chjave gen --length 32 --no-symbols -c"),
                 ok(("b", "mot de passe copié"), ("d", " · 32 caractères · 190 bits · " + CLEAR)),
                 prompt()])


def s_edit():
    def frow(label, value, hint="", selected=False):
        row = lr(["  ", ("d", f"{label:<15}")] + _norm(value), [("d", hint), "  "])
        return sel(*row) if selected else row
    return term([cmd("chjave edit mindlet/ovh"),
                 [("b", "mindlet/ovh"), ("d", " · lisible par Mehdi, Anthony")],
                 None,
                 frow("mot de passe", [("b", "nouveau"), f" · généré · 20 caractères · {ENT}"], "pas encore enregistré", True),
                 frow("identifiant", "mindlet-admin"),
                 frow("adresse", "ovh.com"),
                 frow("code 2fa", "oui"),
                 ["  ", ("d", "+ ajouter un champ")],
                 None,
                 keysline([("↑↓", "choisir"), ("↵", "saisir"), ("g", "générer"), ("ctrl-s", "enregistrer"), ("esc", "annuler")])])


def s_mv():
    return term([cmd("chjave mv perso/notion mindlet/notion"),
                 warn(("b", "mindlet est partagé : Anthony pourra lire cette entrée.")),
                 None,
                 more(("d", f"{'chemin':<15}"), "perso/notion", ("d", "  →  "), ("b", "mindlet/notion")),
                 more(("d", f"{'lisible par':<15}"), "Mehdi", ("d", "  →  "), ("b", "Mehdi, Anthony")),
                 None,
                 ask("Déplacer et chiffrer pour Anthony aussi ? ", ("d", "[o/N] "), "o"),
                 None,
                 ok(("b", "perso/notion déplacé vers mindlet/notion"), ("d", " · chiffré pour 2 personnes · envoyé")),
                 prompt()])


def s_rm():
    return term([cmd("chjave rm mindlet/heroku"),
                 warn(("b", "Tu vas supprimer mindlet/heroku, pour toi et pour Anthony.")),
                 None,
                 more(("d", f"{'identifiant':<15}"), "ops@exemple.fr"),
                 more(("d", f"{'adresse':<15}"), "heroku.com"),
                 more(("d", f"{'modifié':<15}"), "3 mars 2026 par Mehdi"),
                 None,
                 more("L'historique Git garde l'ancienne version. Pour la faire revenir :"),
                 more("  ", ("b", "chjave restore mindlet/heroku")),
                 more(("d", "Si ce mot de passe a fui, change-le aussi sur le site.")),
                 None,
                 ask("Supprimer mindlet/heroku ? ", ("d", "[o/N] "), ("cur", ""), live=True)])


# ================================================================ 4 · synchroniser et remonter le temps
PENDING = [("mindlet/stripe", "aujourd'hui 13:02"), ("banque/qonto", "aujourd'hui 13:24"), ("clients/wifi-bureau", "aujourd'hui 13:50")]


def _changes(rows, indent=14):
    return [[" " * indent, ("t", f"{p:<26}"), ("d", f"{'modifié':<10}"), ("d", when)] for p, when in rows]


def s_status():
    return term([cmd("chjave status"),
                 kv("coffre", ["~/.password-store", ("d", f" · {TOTAL} entrées")], width=12),
                 kv("clé", [MY_KEY, ("d", " · Mehdi Ghoulam · déverrouillée")], width=12),
                 kv("dépôt", [REMOTE, ("d", " · privé")], width=12),
                 kv("synchro", [("a", " 3 à envoyer "), ("d", " · dépôt injoignable depuis 13:02")], width=12),
                 None] + _changes(PENDING) +
                [None,
                 ["  ", ("d", "Ils partiront tout seuls au retour du réseau. Pour essayer maintenant : "), "chjave sync"],
                 prompt()])


def s_sync():
    return term([cmd("chjave sync"),
                 ["  ", ("b", "↓ reçu      "), "2 changements d'Anthony"]] +
                _changes([("clients/gitea-atelier", "hier 18:42"), ("mindlet/apple-developer", "aujourd'hui 09:30")]) +
                [["  ", ("b", "↑ envoyé    "), "3 changements"]] + _changes(PENDING) +
                [None,
                 ok(("b", "À jour"), ("d", f" · {TOTAL} entrées · {REMOTE} · 1,4 s")),
                 prompt()])


VERSIONS = [("v4", "12 nov.  2026  09:14", "Anthony", "mot de passe changé", "a3f9c1e"),
            ("v3", " 2 sept. 2026  16:30", "Mehdi", "code 2FA ajouté", "7be02d4"),
            ("v2", "14 mars  2026  11:02", "Mehdi", "identifiant changé", "c41e8a9"),
            ("v1", " 8 janv. 2026  10:47", "Mehdi", "entrée créée", "19d7f30")]


def s_log():
    rows = []
    for i, (n, when, who, what, sha) in enumerate(VERSIONS):
        rows.append(["  ", ("b", f"{n:<5}"), ("t", f"{when:<23}"), ("t", f"{who:<10}"), ("t", f"{what:<24}"), ("d", f"{sha:<10}"),
                     ("a", " actuelle ") if i == 0 else ""])
    return term([cmd("chjave log mindlet/github"),
                 [("b", "mindlet/github"), ("d", " · 4 versions")],
                 None] + rows +
                [None,
                 ["  ", ("d", "Revenir à une version : "), "chjave restore mindlet/github --to v3"],
                 prompt()])


def s_restore():
    return term([cmd("chjave restore mindlet/github --to v3"),
                 [("b", "Tu remets mindlet/github comme le 2 sept. 2026"), ("d", " · v3, par Mehdi")],
                 None,
                 more(("d", f"{'mot de passe':<15}"), "celui du 12 nov. (Anthony)", ("d", "  →  "), ("b", "celui du 8 janv. (Mehdi)")),
                 more(("d", f"{'identifiant':<15}"), ("d", "inchangé")),
                 more(("d", f"{'code 2fa':<15}"), ("d", "inchangé")),
                 None,
                 more("Rien n'est perdu : la version d'aujourd'hui reste dans l'historique (v4)."),
                 more(("d", "Le site ne change pas : ça ne remet pas l'ancien mot de passe chez GitHub.")),
                 None,
                 ask("Restaurer ? ", ("d", "[o/N] "), "o"),
                 None,
                 ok(("b", "mindlet/github restauré"), ("d", " · c'est maintenant la v5 · envoyé")),
                 more(("d", "Pour annuler : "), "chjave restore mindlet/github --to v4"),
                 prompt()])


# ================================================================ 5 · partager
def s_share():
    return term([cmd("chjave share mindlet --with anthony"),
                 "J'ai une clé publique pour « anthony » :",
                 None,
                 more(("b", "Anthony Menghi"), ("d", " <anthony@exemple.fr>")),
                 more(("d", "3F7A 91D2 08BC 44E6 A1F0  5D2B "), ("b", HIS_KEY)),
                 more(("d", "Vérifie cette empreinte avec lui, de vive voix.")),
                 None,
                 more(("d", f"{'mindlet':<15}"), "9 entrées"),
                 more(("d", f"{'lisible par':<15}"), "Mehdi", ("d", "  →  "), ("b", "Mehdi, Anthony")),
                 None,
                 more("Anthony lira ces 9 entrées, et celles que tu ajouteras dans mindlet."),
                 more(("d", "Des autres dossiers, il ne voit que les noms des entrées.")),
                 None,
                 ask("Partager mindlet avec Anthony ? ", ("d", "[o/N] "), "o"),
                 None,
                 more(("d", f"{'chiffrement':<15}"), gauge(1), ("d", "  9 / 9")),
                 ok(("b", "mindlet partagé avec Anthony"), ("d", " · 9 entrées chiffrées pour 2 personnes · envoyé")),
                 more(("d", "Il les reçoit à sa prochaine synchro.")),
                 prompt()])


def s_revoke():
    head = ["  ", ("d", f"{'dossier':<12}"), ("d", f"{'entrées':<10}"), ("d", "lisible par")]
    rows = [["  ", ("b", f"{f:<12}"), ("t", f"{n:<10}"), ("t", "Mehdi, Anthony" if shared else "Mehdi")]
            for f, n, shared in sorted(FOLDERS)]
    return term([cmd("chjave share"), head] + rows +
                [None,
                 cmd("chjave share clients --revoke anthony"),
                 warn(("b", "Retirer Anthony ne lui reprend pas ce qu'il a déjà lu.")),
                 more("Les 6 entrées de clients restent lisibles par sa clé dans l'historique Git."),
                 more("Après le retrait, change ces 6 mots de passe sur leurs sites."),
                 None,
                 ask("Retirer Anthony de clients ? ", ("d", "[o/N] "), ("cur", ""), live=True)], dark=False)


# ================================================================ 6 · démarrer et diagnostiquer
def _mark(g):
    return [("d", f" {g} "), " "]


def s_init():
    return term([cmd("chjave init"),
                 [("b", "Bienvenue dans Chjave.")],
                 None,
                 more(("b", "1 · Le coffre")),
                 _mark("✓") + ["Trouvé : ~/.password-store", ("d", f" · {TOTAL} entrées · 4 dossiers")],
                 more(("d", "Je l'utilise tel quel. Rien n'est converti, pass marche toujours.")),
                 None,
                 more(("b", "2 · La clé")),
                 _mark("✓") + ["Le coffre est chiffré pour ", ("b", MY_KEY), ("d", " · Mehdi Ghoulam")],
                 _mark("✓") + ["Ta clé privée est sur ce Mac"],
                 None,
                 more(("b", "3 · La synchro")),
                 _mark("✓") + ["Dépôt Git trouvé : " + REMOTE, ("d", " · privé")],
                 ask("Envoyer et recevoir tout seul après chaque changement ? ", ("d", "[O/n] "), "o"),
                 None,
                 more(("b", "À savoir")),
                 warn("Ta clé privée n'existe que sur ce Mac. Sans elle, les 23 entrées sont perdues."),
                 more(("d", "Fais une sauvegarde maintenant : "), "chjave key backup"),
                 _mark("·") + ["Les noms des entrées sont lisibles dans le dépôt. Leur contenu, non."],
                 None,
                 ok(("b", "Chjave est prêt."), ("d", " Essaie : "), "chjave"),
                 prompt()])


def s_doctor():
    def row(mark, label, *text):
        return mark + [("t", f"{label:<17}")] + list(text)

    def sub(*text):
        return [" " * 21] + list(text)
    good = _mark("✓")
    return term([cmd("chjave doctor"),
                 [("d", "Chjave 0.1.0 · macOS 27.0 · zsh")],
                 None,
                 row(good, "gpg", ("d", "GnuPG 2.4.7 · /opt/homebrew/bin/gpg")),
                 row(good, "clé", ("d", MY_KEY + " · Mehdi Ghoulam · valide, n'expire pas")),
                 row([("x", " ✗ "), " "], "agent, pinentry", ("b", "Aucun pinentry graphique n'est installé.")),
                 sub("La phrase secrète ne peut être demandée que dans un terminal."),
                 sub(("d", "Répare : "), "brew install pinentry-mac"),
                 row(good, "coffre", ("d", f"~/.password-store · {TOTAL} entrées · 4 dossiers")),
                 row(good, "dépôt distant", ("d", REMOTE + " · synchronisé il y a 2 min")),
                 row([("w", " ! "), " "], "sauvegarde", ("b", "Aucune sauvegarde connue de ta clé privée.")),
                 sub("Elle n'existe que sur ce Mac."),
                 sub(("d", "Répare : "), "chjave key backup"),
                 row([("w", " ! "), " "], "presse-papiers", ("b", "Raycast tourne et garde peut-être un historique.")),
                 sub("Chjave marque ses copies comme secrètes et les efface après 45 s."),
                 sub(("d", "À faire : "), "vérifie dans Raycast que les copies secrètes sont ignorées."),
                 None,
                 [("b", "1 à réparer · 2 à regarder · 4 en ordre")],
                 [("d", "Commence par : "), "brew install pinentry-mac", ("d", ", puis relance "), "chjave doctor"],
                 prompt()])


def s_help():
    def ex(c, what):
        return ["  ", ("t", f"{c:<32}"), ("d", what)]

    def grp(name, cmds):
        return ["  ", ("d", f"{name:<16}"), ("t", cmds)]

    def opt(flags, what):
        return ["  ", ("t", f"{flags:<18}"), ("d", what)]
    return term([cmd("chjave --help"),
                 [("b", "Chjave"), " · tes mots de passe dans le terminal. Une interface pour pass."],
                 None,
                 [("b", "Exemples")],
                 ex("chjave", "chercher une entrée, copier son mot de passe"),
                 ex("chjave show mindlet/github", "voir une entrée, mot de passe masqué"),
                 ex("chjave otp mindlet/github -c", "copier le code 2FA"),
                 ex("chjave add", "créer une entrée, pas à pas"),
                 ex("chjave sync", "envoyer et recevoir les changements"),
                 None,
                 [("b", "Commandes")],
                 grp("lire", "show  otp  ls"),
                 grp("écrire", "add  gen  edit  mv  rm"),
                 grp("synchroniser", "sync  status"),
                 grp("remonter", "log  restore"),
                 grp("partager", "share"),
                 grp("régler", "init  doctor  completion"),
                 None,
                 [("b", "Options")],
                 opt("-c, --clip", "copier au lieu d'afficher"),
                 opt("    --json", "sortie JSON, pour les scripts"),
                 opt("    --no-input", "ne jamais poser de question"),
                 opt("    --no-color", "sans couleur (NO_COLOR est aussi respecté)"),
                 opt("-h, --help", "cette aide · chjave <commande> --help pour le détail"),
                 None,
                 [("d", f"{'Documentation':<18}"), "https://chjave.exemple/docs"],
                 [("d", f"{'Un souci ?':<18}"), "chjave doctor", ("d", ", puis "), "https://chjave.exemple/aide"],
                 prompt()])


# ================================================================ 7 · quand ça se passe mal, et pour les scripts
def s_notfound():
    return term([cmd("chjave show mindlet/githb"),
                 fail(("b", "mindlet/githb n'existe pas.")),
                 None,
                 more(("d", "Tu voulais peut-être :")),
                 more("  chjave show mindlet/github"),
                 more("  chjave show mindlet/gitlab"),
                 None,
                 more(("d", "Tout voir : "), "chjave ls mindlet"),
                 prompt()])


def s_locked():
    return term([cmd("chjave show mindlet/ovh", host="serveur "),
                 fail(("b", "Ta clé est verrouillée, et je n'ai pas pu te demander la phrase secrète.")),
                 None,
                 more(("d", "Ce qui s'est passé")),
                 more("  Tu es connecté en SSH. gpg-agent n'a trouvé aucun terminal où poser la question."),
                 more(("d", "  gpg dit seulement : « Inappropriate ioctl for device ».")),
                 None,
                 more(("d", "Quoi faire")),
                 more("  export GPG_TTY=$(tty)"),
                 more("  chjave show mindlet/ovh"),
                 None,
                 more(("d", "Pour le régler une fois pour toutes : "), "chjave doctor"),
                 [("p", "serveur $ "), ("cur", "")]], title="mehdi — ssh serveur")


def s_offline():
    return term([cmd("chjave edit clients/wifi-bureau --gen"),
                 ok(("b", "clients/wifi-bureau modifié"), ("d", " · nouveau mot de passe copié")),
                 warn("Pas encore envoyé : github.com ne répond pas. ", ("b", "3 changements à envoyer.")),
                 None,
                 cmd("chjave sync"),
                 fail(("b", "Je n'arrive pas à joindre github.com.")),
                 None,
                 more(("d", "Ce qui s'est passé")),
                 more("  Pas de réponse après 10 s. Tu es sans doute hors ligne."),
                 more("  Rien n'est perdu : tes 3 changements sont enregistrés sur ce Mac."),
                 None,
                 more(("d", "Quoi faire")),
                 more("  Rien. Chercher, copier et modifier marchent sans réseau."),
                 more("  L'envoi repartira tout seul. Pour réessayer maintenant : ", ("b", "chjave sync")),
                 prompt()])


def s_conflict():
    def side(who, when, what, selected=False):
        row = ["    ", ("b", f"{who:<11}"), ("t", f"{when:<21}"), ("t", what)]
        row = lr(row, ["  "])
        return sel(*row) if selected else row
    return term([cmd("chjave sync"),
                 ["  ", ("b", "↓ reçu      "), "1 changement d'Anthony"],
                 warn(("b", "Conflit sur mindlet/ovh."), " Anthony et toi l'avez changé chacun de votre côté."),
                 None,
                 side("toi", "aujourd'hui 13:40", "mot de passe changé", True),
                 side("Anthony", "aujourd'hui 11:15", "mot de passe changé · code 2FA ajouté"),
                 None,
                 more("Garde la version qui marche sur le site. L'autre reste dans l'historique."),
                 None,
                 keysline([("↑↓", "choisir"), ("↵", "garder celle-ci"), ("esc", "décider plus tard")])])


def s_json():
    def j(k, val, last=False):
        return ["  ", ("d", f'"{k}": '), ("t", val), ("d", "" if last else ",")]
    return term([cmd("chjave show mindlet/github --json"),
                 [("d", "{")],
                 j("path", '"mindlet/github"'),
                 j("username", '"contact@exemple.fr"'),
                 j("url", '"github.com"'),
                 j("otp", "true"),
                 j("readers", '["Mehdi Ghoulam", "Anthony Menghi"]'),
                 j("modified_at", '"2026-11-12T09:14:00+01:00"', True),
                 [("d", "}")],
                 None,
                 cmd("chjave ls | grep git"),
                 "clients/gitea-atelier",
                 "mindlet/github",
                 "mindlet/gitlab",
                 "perso/github",
                 None,
                 cmd("chjave show mindlet/gitlab \\"),
                 [("c", "    | docker login registry.gitlab.com -u contact@exemple.fr --password-stdin")],
                 "Login Succeeded",
                 prompt()])


def s_codes():
    def code(n, what):
        return ["  ", ("b", f"{n:<6}"), ("t", what)]
    return term([cmd("chjave show mindlet/githb 2>/dev/null; echo $?"),
                 "3",
                 None,
                 cmd("chjave help codes"),
                 code("0", "tout s'est bien passé"),
                 code("1", "erreur inattendue"),
                 code("2", "commande mal écrite"),
                 code("3", "entrée introuvable"),
                 code("4", "clé verrouillée ou absente"),
                 code("5", "dépôt injoignable"),
                 code("6", "conflit à régler"),
                 code("130", "interrompu par ctrl-c"),
                 None,
                 cmd("NO_COLOR=1 chjave otp mindlet/github -c"),
                 [" ✓  ", ("b", "code 2FA de mindlet/github copié"), ("d", " · il change dans 16 s")],
                 prompt()])


def s_completion():
    def c(name, what):
        return [("t", f"{name:<10}"), ("d", "-- " + what)]
    return term([[("p", "$ "), ("c", "chjave s"), ("d", "  ⇥")],
                 c("share", "partager un dossier"),
                 c("show", "voir une entrée"),
                 c("status", "l'état du coffre et de la synchro"),
                 c("sync", "envoyer et recevoir"),
                 None,
                 [("p", "$ "), ("c", "chjave show mindlet/g"), ("d", "  ⇥")],
                 "mindlet/github    mindlet/gitlab    mindlet/google-workspace",
                 None,
                 cmd("chjave completion install"),
                 "Je vais écrire ~/.zfunc/_chjave et ajouter une ligne à ~/.zshrc :",
                 more(("d", "fpath=(~/.zfunc $fpath)")),
                 ask("D'accord ? ", ("d", "[O/n] "), "o"),
                 ok(("b", "Complétion installée pour zsh"), ("d", " · ouvre un nouveau terminal")),
                 prompt()])


# ================================================================ la planche
def scr(title, node, note, tags=("proto",), sys_=None):
    return screen(title, node, note=note, w=W, tags=tags, sys=sys_)


def sec(title, intro, screens):
    """section() du kit, avec un espace entre les rangées quand les écrans passent à la ligne."""
    s = section(title, intro, screens)
    s["children"][-1]["props"]["crossGap"] = 64
    return s


def make():
    with theme(LIGHT):
        a = sec("Le geste principal", "Tu tapes chjave, trois lettres, puis Entrée. Le même geste que la fenêtre flottante, sans quitter le terminal.", [
            scr("01 chjave · le sélecteur", s_picker(),
                "Tu tapes chjave, rien d'autre. Le sélecteur prend tout le terminal, sur l'écran alternatif : ton historique revient intact à la sortie. La liste est triée par usage et la première ligne est déjà sélectionnée, donc chjave puis ↵ suffit pour le compte le plus utilisé. Dans un script ou un pipe, il n'y a personne pour choisir : chjave seul affiche alors l'aide courte (clig.dev : rien d'interactif si l'entrée n'est pas un terminal).",
                sys_="La fenêtre, la police et les teintes exactes sont celles du terminal de l'utilisateur. Chjave ne demande que les 16 couleurs ANSI ; la planche montre un profil aux couleurs de Chjave. Aucune couleur si NO_COLOR est défini et non vide (no-color.org), si TERM=dumb, avec --no-color, ou quand la sortie n'est pas un terminal (clig.dev)."),
            scr("02 Filtre « git »", s_filter(),
                "Chaque frappe réduit la liste, le compteur passe à 4 / 23. Les lettres trouvées sont grasses et soulignées, pas colorées : on comprend pourquoi une ligne est là, et le violet reste réservée à la sélection. L'identifiant départage mindlet/github et perso/github. Un terminal ne reçoit pas ⌘ : le code 2FA est sur ctrl-o (o comme OTP), là où la fenêtre flottante utilise ⌘↵. chjave git ouvre le sélecteur déjà filtré."),
            scr("03 Retour au shell", s_back(),
                "↵ : le sélecteur disparaît, une seule ligne reste. Elle dit ce qui est dans le presse-papiers et quand il sera vidé (clig.dev : « si tu changes un état, dis-le »). La commande rend la main tout de suite, l'effacement se fait en arrière-plan, comme pass -c. Pour le code, on relance : mindlet/github est maintenant en tête, donc chjave puis ctrl-o. Le violet est toujours un fond avec un texte noir imposé : son contraste ne dépend pas du thème du terminal.",
                sys_="La copie porte le type « org.nspasteboard.ConcealedType » : les historiques de presse-papiers l'ignorent."),
            scr("04 Détail · terminal clair", s_detail(),
                "Tab ouvre l'entrée sans quitter le sélecteur. Chaque champ porte sa touche, et ↵ copie toujours le mot de passe. Il reste masqué : r le révèle, il se masque de nouveau après 10 secondes. Le code 2FA s'affiche avec le temps qu'il lui reste. Sur fond clair rien ne change : le violet est un fond, tout le reste est de l'encre.",
                tags=("ensuite", "clair")),
        ])
        b = sec("Lire", "Les commandes de pass, en plus lisible. Rien n'est affiché en clair sans le demander.", [
            scr("05 chjave show", s_show(),
                "Une entrée, c'est une fiche : les champs sont alignés, quel que soit l'ordre des lignes dans le fichier. Le mot de passe est masqué, et le masque fait toujours 16 points pour ne rien dire de sa longueur. --reveal l'affiche, -c le copie, --field donne un champ seul, sans décor. Dans un pipe, show écrit le mot de passe seul : il remplace pass show … | head -1 sans changer tes scripts."),
            scr("06 chjave otp", s_otp(),
                "Le code, puis le temps qu'il lui reste : la barre est figée à l'instant de l'affichage, la commande rend la main tout de suite. -c copie au lieu d'afficher. Quand l'entrée n'a pas de 2FA, l'erreur le dit et donne la commande qui l'ajoute. Dans un pipe, le code sort sans espace ni barre."),
            scr("07 chjave ls · terminal clair", s_ls(),
                "L'arbre de pass, avec trois choses en plus : le nombre d'entrées, les dossiers partagés, et « 2fa » sur les entrées qui ont un code. L'ordre est alphabétique, donc prévisible ; l'ordre d'usage est réservé au sélecteur. Les filets sont du décor (Brume) : sans eux, l'indentation suffit à lire. Dans un pipe, ls écrit un chemin par ligne.",
                tags=("proto", "clair")),
        ])
        c = sec("Écrire", "Créer, générer, modifier, ranger, supprimer. Chaque changement est chiffré, enregistré dans Git et envoyé, puis une ligne dit ce qui s'est passé.", [
            scr("08 chjave add · en cours", s_add_live(),
                "Cinq questions, toutes visibles d'entrée : on sait où on en est et ce qui reste. La pastille violette marque la question en cours. Le chemin se complète avec tab, et la ligne du dessous dit avec qui l'entrée sera partagée avant même qu'elle existe. ↑ revient à la question d'avant, esc annule sans rien écrire."),
            scr("09 chjave add · terminé", s_add_done(),
                "Le mot de passe est généré par défaut (s pour le saisir, sans écho). Pour le 2FA, on colle l'adresse otpauth:// donnée par le site : elle n'est jamais réaffichée, Chjave dit seulement ce qu'il a reconnu. La dernière ligne résume : ajouté, pour qui, envoyé. Tout se fait aussi sans question, pour les scripts : chjave add mindlet/sentry --user … --gen (clig.dev : ne jamais rendre une question obligatoire, ne pas lire un secret dans une option)."),
            scr("10 chjave gen", s_gen(),
                "Trois familles, les mêmes que dans l'app : aléatoire, mots, code PIN. La force est donnée en bits, calculée et pas estimée (20 caractères parmi 94 : 131 bits). gen ne range rien, il imprime : le mot de passe part sur la sortie standard, la ligne grise sur la sortie d'erreur, donc chjave gen | … ne transmet que le mot de passe.",),
            scr("11 chjave edit", s_edit(),
                "La fiche devient un formulaire : ↑↓ choisit un champ, g génère un nouveau mot de passe, ↵ le saisit. Ce qui a changé est marqué « pas encore enregistré » jusqu'à ctrl-s. Après l'enregistrement, une ligne confirme et rappelle que l'ancienne version reste dans l'historique. chjave edit --editor ouvre le fichier dans $EDITOR, comme pass edit.",
                tags=("ensuite",)),
            scr("12 chjave mv", s_mv(),
                "Renommer dans le même dossier ne pose aucune question. Ici l'entrée entre dans un dossier partagé : Chjave dit qui pourra la lire avant de la chiffrer de nouveau, et attend un oui. La réponse par défaut est non (clig.dev : confirmer avant toute action risquée). --yes répond d'avance dans un script.",
                tags=("ensuite",)),
            scr("13 chjave rm", s_rm(),
                "Avant de supprimer, Chjave montre ce qui va partir et pour qui. Il dit aussi la vérité sur Git : l'ancienne version reste dans l'historique, ce qui permet de la restaurer, mais ne protège pas un mot de passe qui a fui. Une entrée se confirme par o ; un dossier entier (rm -r) demande de taper son nom (clig.dev : plus c'est grave, plus la confirmation est difficile à donner par accident).",
                tags=("ensuite",)),
        ])
        d = sec("Synchroniser et remonter le temps", "Là où pass fait le commit mais pas le push, Chjave fait les deux, et montre toujours où en est la copie sur GitHub.", [
            scr("14 chjave status · 3 à envoyer", s_status(),
                "Une commande pour voir l'état : le coffre, la clé, le dépôt, la synchro. L'envoi est automatique après chaque changement ; « à envoyer » n'apparaît que si le réseau a manqué, et la ligne dit depuis quand. Le violet marque ce qui va partir. Le pied du sélecteur affiche le même état à la place de « synchronisé » (clig.dev : rendre l'état du système facile à voir)."),
            scr("15 chjave sync", s_sync(),
                "Reçu, puis envoyé, puis une ligne de résumé. On lit des noms d'entrées et des personnes, pas des messages Git. Pendant l'échange, une ligne « connexion à github.com… » s'affiche en moins de 100 ms, pour que le terminal ne paraisse jamais figé (clig.dev : répondre vite compte plus qu'aller vite)."),
            scr("16 chjave log", s_log(),
                "L'histoire d'une entrée : quand, qui, quel champ. Jamais la valeur : le résumé vient du message de commit que Chjave écrit au moment du changement, rien n'est déchiffré. Les versions sont numérotées pour les humains ; l'identifiant Git reste là, en retrait, pour qui en a besoin. Le violet dit où tu es.",
                tags=("ensuite",)),
            scr("17 chjave restore", s_restore(),
                "Avant de restaurer, Chjave dit ce qui change, champ par champ, sans montrer de secret. Restaurer ajoute une version au lieu d'en effacer : on peut toujours revenir en arrière, et la ligne finale donne la commande pour le faire. Il rappelle aussi que le site, lui, n'a pas changé. Sans --to, la liste de l'écran 16 s'ouvre avec une ligne sélectionnée.",
                tags=("ensuite",)),
        ])
        e = sec("Partager", "Un dossier, des personnes. Partager, c'est chiffrer le dossier pour une clé de plus ; Chjave le dit avec des noms.", [
            scr("18 chjave share --with", s_share(),
                "Tu donnes un prénom, Chjave trouve la clé publique et montre son empreinte : c'est le seul moment où il faut vérifier quelque chose avec l'autre personne. Il dit ensuite ce qu'Anthony pourra lire, et ce qu'il verra sans pouvoir le lire (les noms des entrées sont en clair dans le dépôt). La barre avance pendant le chiffrement, la dernière ligne résume.",
                tags=("ensuite",)),
            scr("19 chjave share · qui lit quoi, et retirer", s_revoke(),
                "Sans argument, share répond à la question « qui peut lire quoi ? ». Retirer quelqu'un est le cas où il faut être honnête : sa clé déchiffre toujours les anciennes versions gardées par Git. Chjave le dit avant, et donne la seule vraie parade : changer les mots de passe.",
                tags=("ensuite", "clair")),
        ])
        f = sec("Démarrer et diagnostiquer", "Chjave part de ce qui existe déjà sur le Mac, et sait dire ce qui ne va pas.", [
            scr("20 chjave init", s_init(),
                "Trois étapes, et une seule question quand tout est déjà là : Chjave détecte le coffre, la clé et le dépôt, et ne convertit rien. Sans coffre, l'étape 2 propose tes clés GPG ou d'en créer une, et l'étape 3 de créer le dépôt. Deux choses sont dites une fois, ici : la clé privée n'existe qu'à un endroit, et les noms des entrées sont lisibles dans le dépôt."),
            scr("21 chjave doctor", s_doctor(),
                "Sept contrôles, dans l'ordre où les choses dépendent les unes des autres. Ce qui va bien reste gris et tient sur une ligne ; seul ce qui demande ton attention prend une couleur, et chaque problème porte sa réparation. Le plus important est à la fin, là où l'œil s'arrête : par quoi commencer (clig.dev). doctor sort avec un code d'erreur s'il reste quelque chose à réparer."),
            scr("22 chjave --help", s_help(),
                "L'aide tient sur un écran et commence par des exemples : on apprend une commande en la voyant écrite (clig.dev : « lead with examples »). Les commandes sont rangées par intention, les plus courantes d'abord, avec les noms de pass. Deux liens à la fin : la documentation, et quoi faire en cas de souci. Les adresses sont des exemples."),
        ])
        g = sec("Quand ça se passe mal, et pour les scripts", "Chaque erreur dit ce qui s'est passé, puis quoi faire. Et tout ce qu'un humain lit, un script peut le lire aussi.", [
            scr("23 Entrée introuvable", s_notfound(),
                "Une faute de frappe ne doit pas coûter une recherche. Chjave propose les entrées proches sous forme de commandes prêtes à copier, mais ne les lance pas à ta place (clig.dev : suggérer, ne pas imposer). Le message part sur la sortie d'erreur, le code de sortie est 3."),
            scr("24 Clé verrouillée", s_locked(),
                "C'est l'erreur générique qui cachait la vraie cause. gpg dit « Inappropriate ioctl for device » ; Chjave traduit, cite le message d'origine en gris pour qui veut chercher, et donne les deux lignes à taper (clig.dev : attraper les erreurs et les réécrire pour des humains).",
                sys_="Sur le Mac, hors SSH, la phrase secrète est demandée par pinentry-mac, dans une fenêtre du système : ce n'est pas une erreur, et Chjave ne la dessine pas."),
            scr("25 Hors ligne", s_offline(),
                "Sans réseau, tout marche sauf l'envoi. Une modification réussit et le dit, avec un avertissement d'une ligne et le compteur. Si tu lances sync toi-même, c'est un échec, mais un échec calme : rien n'est perdu, et la bonne réponse est souvent de ne rien faire. Le délai est de 10 secondes, réglable (clig.dev : tout appel réseau doit avoir un délai)."),
            scr("26 Conflit", s_conflict(),
                "Deux associés, le même mot de passe changé des deux côtés. Pas de diff Git : qui, quand, quoi, comme dans la fenêtre flottante. Ta version est sélectionnée, ↵ garde la ligne choisie, l'autre reste dans l'historique. Le reste de la synchro n'est pas bloqué. Avec --no-input, sync s'arrête sur le code 6 sans rien choisir : chjave sync --keep mine ou --keep theirs tranche.",
                tags=("ensuite",)),
            scr("27 --json et les pipes", s_json(),
                "--json existe sur toutes les commandes de lecture, avec des clés stables, en anglais quelle que soit la langue du système : un script ne doit pas casser parce que le Mac est en français. Le mot de passe n'y figure pas sans --reveal. Dans un pipe, la sortie change de forme toute seule : un chemin par ligne pour ls, le mot de passe seul pour show, ni couleur ni décor. Les données vont sur la sortie standard, les messages sur la sortie d'erreur (clig.dev)."),
            scr("28 Codes de sortie, et sans couleur", s_codes(),
                "Zéro quand tout va bien, et un code par grande famille d'échec, pour qu'un script sache réagir sans lire le texte (clig.dev). Avec NO_COLOR, la même ligne perd sa pastille mais pas son sens : ✓, ! et ✗ portent l'information, la couleur ne fait que la souligner."),
            scr("29 Complétion", s_completion(),
                "Tab complète les commandes, avec une ligne d'explication, et les chemins des entrées. Seuls les noms de fichiers sont lus : rien n'est déchiffré, la clé n'est jamais demandée. L'installation touche à un fichier qui n'est pas à Chjave : il dit exactement ce qu'il va écrire, et attend ton accord (clig.dev).",
                tags=("ensuite",)),
        ])
    return board("03-cli", "La ligne de commande.",
                 "Pour les scripts, les serveurs, et le plaisir du terminal. Les habitudes de pass, les mêmes mots que l'app, et une règle : dire ce qui vient de se passer.",
                 [a, b, c, d, e, f, g], w=3200)


if __name__ == "__main__":
    build(make(), only=sys.argv[1] if len(sys.argv) > 1 else None)
