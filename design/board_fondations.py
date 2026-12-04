"""Planche 00 : les fondations. Couleurs, typographie, grille, icônes, composants, en clair et en sombre."""
import sys

from kit import *


def swatch(name, role, hexa, on, ratio=None):
    return v([h([t(hexa, size=11, fam=MONO, color=on, lh=16)], w=168, h=88, pad=10, fill=hexa, stroke=LIGHT.line, align="max"),
              t(name, size=14, weight=600, lh=20), t(role, size=12, color=C.text2, lh=17, w=168),
              ratio and lab(ratio)], gap=4)


def colours():
    L = LIGHT
    row1 = [swatch("Lait", "Le papier. Fond de tout.", L.bg, L.ink),
            swatch("Carte", "Pieds, en-têtes, champs au repos.", L.surface, L.ink),
            swatch("Grille", "Filets fins.", L.line, L.ink),
            swatch("Nuit", "Texte, filets forts, bouton plein.", L.ink, L.bg, "17,6:1 sur lait"),
            swatch("Ardoise", "Texte secondaire.", L.text2, L.bg, "5,9:1 sur lait"),
            swatch("Brume", "Décor, désactivé. Jamais une info seule.", L.text3, L.ink, "2,8:1 · décor"),
            swatch("Myrte", "Tu es ici. Ce qui va partir. Sur fond clair.", MYRTE, LAIT, "9,6:1 texte lait"),
            swatch("Lavande", "Le même rôle, sur fond sombre.", LAVANDE, NUIT, "9,6:1 texte nuit"),
            swatch("Signal", "Avertissement, en aplat.", L.warn, L.ink),
            swatch("Brique", "Erreur, suppression.", L.danger, L.bg, "5,0:1 sur lait")]
    return h(row1, gap=16, wrap=True, w="fill")


def types():
    rows = [("Titre d'écran", t("Rien ne correspond à « zzz ».", size=20, weight=500, lh=28), "Inter 20 / 28 · 500"),
            ("Saisie", t("Chercher une entrée", size=17, weight=500, lh=24), "Inter 17 / 24 · 500"),
            ("Ligne de liste", t("apple-developer", size=14, weight=500, lh=20), "Inter 14 / 20 · 500"),
            ("Corps", t("Le mot de passe part dans le presse-papiers.", size=13, lh=18), "Inter 13 / 18 · 400"),
            ("Étiquette", lab("mot de passe copié", color=C.ink), "JetBrains Mono 10,5 / 16 · 500 · capitales +8 %"),
            ("Touche", h([key("⌘↵"), key("TAB"), key("ESC")], gap=6), "JetBrains Mono 10 / 14 · bordée"),
            ("Code 2FA", otp_code("482 913"), "JetBrains Mono 34 / 40 · chiffres tabulaires"),
            ("Terminal", mono("chjave show mindlet/github"), "JetBrains Mono 13 / 20")]
    return v([[h([lab(n, w=160), h([node], w=520, align="center"), lab(spec)], gap=24, align="center", pad=[14, 0, 14, 0], w="fill"),
               hr()] for n, node, spec in rows], w=1200)


def icons():
    cells = [v([h([icon(n, size=24)], w=64, h=64, stroke=C.line, align="center", justify="center"), lab(n, size=9)], gap=6,
               align="center") for n in ICONS]
    return h(cells, gap=12, wrap=True, w=1600)


def components():
    col1 = v([lab("boutons"), h([btn("Enregistrer", k="⌘↵"), btn("Annuler", "secondary", k="ESC"), btn("Modifier", "ghost", ico="pencil"),
                                 btn("Supprimer", "danger", ico="trash"), btn("Copier", "accent", ico="copy"), btn("Indisponible", "disabled")],
                                gap=10, align="center", wrap=True, w=560),
              lab("tailles"), h([btn("Petit", size="s"), btn("Moyen"), btn("Grand", size="l")], gap=10, align="center"),
              lab("touches et pastilles"), h([keys([("↵", "copier"), ("⌘↵", "code 2fa"), ("ESC", "fermer")]), tag("2fa"), tag("proto", solid=True),
                                             tag("partagé", color=C.ink)], gap=16, align="center", wrap=True, w=560),
              lab("choix"), h([segmented(["Aléatoire", "Mots", "Code PIN"], 0), toggle(True), toggle(False), check(True, "Chiffres"),
                               check(False, "Symboles")], gap=16, align="center", wrap=True, w=560),
              lab("jauges"), h([meter(4, label="très fort · 142 bits"), meter(2, label="moyen")], gap=24, align="center"),
              progress(0.6, w=320)], gap=14, w=560)
    col2 = v([field("identifiant", "contact@exemple.fr"), field("mot de passe", "x", secret=True, focus=True, trailing=icon("eye")),
              field("adresse", "", placeholder="exemple.fr", help_="Sert au remplissage automatique."),
              field("chemin", "mindlet/", error="Ce nom existe déjà."),
              banner("3 changements à envoyer.", "info", action=btn("Envoyer", "secondary", size="s")),
              banner("La sauvegarde de ta clé date de plus de 6 mois.", "warn"),
              banner("Déchiffrement impossible : clé introuvable.", "danger"),
              banner("Tout est à jour.", "ok")], gap=14, w=420)
    col3 = v([lab("confirmation"), toast("mot de passe copié", "mindlet/github · effacé dans 45 s"),
              lab("personnes"), h([avatar("MG", solid=True), avatar("AM"), avatar("+2")], gap=6),
              lab("signe provisoire"), h([mark(12), mark(24), mark(48)], gap=16, align="max")], gap=14)
    return h([col1, col2, col3], gap=56, pad=32, fill=C.bg, stroke=C.ink)


def grid():
    steps = [4, 8, 12, 16, 20, 24, 32, 48, 64]
    return h([v([rect(s, s, fill=C.ink), lab(str(s))], gap=8, align="min") for s in steps], gap=24, align="max")


def make():
    with theme(LIGHT):
        s_col = section("Couleurs", "Les neutres de la charte Mindlet et un violet propre à Chjave, en deux tons : profond sur fond clair, pastel sur fond sombre. Les rapports de contraste sont calculés (WCAG 2.2).",
                        [colours()])
        s_typ = section("Typographie", "Inter porte ce qu'on lit. JetBrains Mono porte ce que le système dit : étiquettes, touches, chemins, codes.",
                        [types()])
        s_grid = section("Espacements", "Unité de 8 px, demi-unité de 4 px pour le fin. Aucun arrondi là où c'est nous qui dessinons.", [grid()])
        s_ico = section("Icônes", "Grille de 16, trait de 1,5 px, extrémités carrées. Dessinées pour Chjave, sans bibliothèque externe.", [icons()])
        s_cmp = section("Composants · clair", "Chaque action porte sa touche. La sélection est le seul aplat violet : Myrte, texte lait.", [components()])
    with theme(DARK):
        dark = components()
    with theme(LIGHT):
        s_dark = section("Composants · sombre", "Mêmes composants, thème Nuit. Le violet garde son rôle et son contraste : Lavande, texte nuit.", [dark])
    return board("00-fondations", "Les fondations.", "Tout ce dont les écrans sont faits. Si une valeur change ici, elle change partout.",
                 [s_col, s_typ, s_grid, s_ico, s_cmp, s_dark], w=2000)


if __name__ == "__main__":
    build(make(), only=sys.argv[1] if len(sys.argv) > 1 else None)
