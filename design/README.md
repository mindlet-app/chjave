# Chjave : cahier des maquettes

Chjave (« clé » en corse) est une interface pour `pass`, le gestionnaire de mots de passe Unix :
un fichier `.gpg` par compte, dans `~/.password-store`, versionné par Git. Les données ne dépendent
pas de l'app : on peut la jeter sans rien perdre. Outil interne de SAS Mindlet (deux associés,
Mehdi et Anthony), pensé pour pouvoir être publié en open source.

Quatre surfaces, un seul cœur Rust (`chjave-core`) :

| Surface | Pour quoi | Fichier |
|---|---|---|
| Fenêtre flottante macOS | Trouver et copier en deux secondes, sans quitter l'app en cours | `board_mac_panel.py` |
| Application macOS (fenêtre) | Gérer : ranger, modifier, partager, historique, réglages, santé | `board_mac_app.py` |
| Ligne de commande | Scripts, serveurs, et le plaisir du terminal | `board_cli.py` |
| iPhone | La même chose en poche, et le remplissage automatique partout | `board_ios.py` |

`board_fondations.py` montre les tokens et les composants. `kit.py` est la seule source de style.

**Un seul fichier FigCraft : `chjave.figcraft`**, une page par planche (00 Fondations, 01 Mac · Fenêtre flottante,
02 Mac · Application, 03 Ligne de commande, 04 iPhone, 05 Architecture). `python3 build_all.py` le reconstruit
à partir des `board_*.py`. Ne jamais créer d'autre `.figcraft` dans ce dossier.

## Ce qu'on a appris en utilisant l'existant (4 décembre 2026)

Chaque point est un défaut vécu avec `pass` et l'extension Raycast. Les écrans doivent tous y répondre.

1. **Deux `Entrée` pour un mot de passe.** → Un seul geste : `↵` copie le mot de passe, `⌘↵` copie le code 2FA.
2. **Le mot de passe copié reste dans l'historique du presse-papiers.** → Copie marquée « secrète »,
   effacée après 45 s, et on le dit à l'écran avec un compte à rebours.
3. **Le code 2FA n'était reconnu que sur une ligne précise du fichier.** → Un compte = une entrée, avec
   mot de passe, identifiant, adresse et 2FA ensemble, quel que soit l'ordre des lignes.
4. **`pass` fait le commit mais pas le push.** → La synchro est automatique, et son état est toujours visible
   (à jour, 3 à envoyer, hors ligne, conflit).
5. **Une erreur générique cachait la vraie cause.** → Chaque erreur dit ce qui s'est passé et quoi faire.
6. **La clé privée n'existe qu'à un endroit.** → L'app sait si la sauvegarde existe et le rappelle.
7. **Les noms de fichiers sont en clair dans le dépôt.** → On le dit une fois, à la création.

## Principes UX

1. **Un geste, un résultat.** L'action la plus fréquente est toujours sur `↵`.
2. **Le clavier d'abord.** Toute action visible porte sa touche. La souris marche, mais n'est jamais nécessaire.
3. **Rien en clair sans le demander.** Mots de passe masqués, révélés à la demande, jamais dans un journal.
4. **L'état se voit.** Synchro, verrouillage, expiration d'un code, contenu du presse-papiers.
5. **Deux voix.** Inter pour ce qu'on lit. JetBrains Mono en capitales pour ce que le système dit.
6. **Natif là où le système décide.** Touch ID, Face ID, clavier, remplissage automatique, feux des fenêtres :
   on montre ce que macOS et iOS dessinent, tel quel, avec l'annotation SYSTÈME. Notre DA s'applique
   à tout ce que nous dessinons nous-mêmes.

## Direction artistique

Références regardées : mistral.ai, laravel.com, bundle.social. Leurs codes communs, repris ici :
papier chaud, encre presque noire, aucun arrondi, filets de 1 px qui dessinent la grille, étiquettes
mono en capitales, une couleur vive en aplat et rarement.

- **Couleurs** : les neutres de la charte Mindlet (Lait, Carte, Grille, Nuit, Brume, Signal, Brique) et un violet propre
  à Chjave, en deux tons de la même teinte : Myrte (profond, sur fond clair) et Lavande (pastel, sur fond sombre).
  Le texte posé dessus garde 9,6:1 dans les deux cas. Voir `kit.py` : deux lignes à changer pour changer de couleur.
- **Le violet ne veut dire qu'une chose** : « tu es ici » ou « voilà ce qui va partir ». Jamais décorative.
  Une seule zone violette par écran, deux au grand maximum.
- **Angles droits** pour tout ce que nous dessinons. Les coins arrondis d'une fenêtre macOS standard,
  d'un iPhone ou d'un clavier iOS appartiennent au système : on les garde.
- **Unité** 8 px, demi-unité 4 px. Zones tactiles iOS ≥ 44 pt. Texte courant ≥ 13 px sur Mac, ≥ 16 pt sur iPhone.
- **Contraste** : AA au minimum (4,5:1 pour le texte). Brume (`text3`) ne porte jamais une information seule.
- **Thèmes** : clair (Lait) et sombre (Nuit). Montrer les écrans clés dans les deux.
- **Ton des textes** : français, tutoiement, phrases courtes, un bouton dit ce qu'il fait (« Copier le code », pas « OK »).
- **Signe** : un C carré qui garde un carré violet, avec une porte à droite. Construit sur 8 unités dans `brand/build_brand.py`, qui sort aussi l'icône de l'app. Voir `brand/README.md`.

## Données d'exemple

Toujours celles de `kit.py` (`ENTRIES`, `FOLDERS`, `PEOPLE`, `TOTAL`). Elles sont fictives : aucun vrai
compte, aucun vrai mot de passe. Les dossiers `mindlet` et `clients` sont partagés entre Mehdi et Anthony ;
`banque` et `perso` sont à Mehdi seul.

## Mode d'emploi du kit

```python
import sys
from kit import *

def mon_ecran():
    return v([h([t("github", size=17, weight=600), grow(), tag("2fa")], pad=20, w="fill", align="center"),
              hr(C.ink),
              field("identifiant", "contact@exemple.fr")], w=640, fill=C.bg, stroke=C.ink)

def make():
    s = section("Titre de section", "Une phrase sur ce que la section montre.",
                [screen("01 Nom de l'écran", mon_ecran(), note="Ce que l'utilisateur fait ici, et pourquoi c'est conçu ainsi.",
                        w=640, tags=("proto",), sys="Ce que le système dessine sur cet écran, s'il y a lieu.")])
    return board("03-cli", "Titre de la planche.", "Deux lignes d'introduction.", [s], w=3200)

if __name__ == "__main__":
    build(make(), only=sys.argv[1] if len(sys.argv) > 1 else None)
```

- `python3 board_x.py` écrit `out/<planche>/NN-section.png` (échelle 2, pour relire) et `out/<planche>.png` (ensemble).
  Ce sont des images de relecture. Le fichier à ouvrir dans FigCraft est `chjave.figcraft` (`python3 build_all.py`).
- `python3 board_x.py mot` ne régénère que les sections dont le titre contient `mot`. À utiliser pour itérer.
- Thème sombre : `with theme(DARK): ecran = mon_ecran()`. Les couleurs `C.ink`, `C.bg`… suivent le thème courant.
- `screen(..., w=N)` : toujours donner la largeur de l'écran, l'annotation s'y aligne.

### Pièges connus de FigCraft (déjà rencontrés)

- **Jamais de coordonnées.** Tout passe par `h()`, `v()`, `gap`, `pad`. Une exception : les enfants d'un
  cadre sans mise en page (voir `icon()`), où `x` et `y` sont relatifs au parent.
- **Texte qui doit passer à la ligne** : `t(..., grow=True)` dans une boîte de largeur connue, ou `t(..., w=N)`.
- **`sizingV: fill` est peu fiable dans une rangée de hauteur libre.** Pour un filet vertical entre deux cellules,
  utiliser `box(..., stroke=C.line, sides=(0, 0, 0, 1))`. `vr()` et `vgrow()` seulement dans une hauteur fixe.
- **Filets** : `hr()` dans une pile verticale, ou `sides=(haut, droite, bas, gauche)` sur la boîte.
- **Pousser à droite** : `grow()` dans une rangée de largeur connue (`w="fill"` ou fixe).
- **Glyphes** : `↵ ⌘ ⌥ ⇧ ⌃ ⇥ → ← ↑ ↓ • · ›` existent dans Inter et JetBrains Mono. Pas d'emoji.
- **Ombres** : `effects=shadow()` seulement sur ce qui flotte vraiment (fenêtre, bandeau), posé sur le fond de planche.
- Si une brique manque, la définir **dans ton fichier de planche**, pas dans `kit.py` (plusieurs planches
  se construisent en même temps). Signaler dans le compte rendu ce qui mériterait d'entrer dans le kit.

## Boucle de relecture (obligatoire)

Après chaque section : générer, **ouvrir le PNG**, le regarder comme un designer, corriger, régénérer.
Vérifier dans l'ordre : débordements et textes coupés, alignements sur la grille, hiérarchie (qu'est-ce que
l'œil voit en premier ?), une seule zone violette, contraste, cohérence avec `out/00-fondations/` et avec
`out/01-mac-fenetre-flottante/`, fautes de français. Deux ou trois passes par section en général.

Chaque écran porte une annotation qui dit **ce que l'utilisateur fait** et **pourquoi c'est conçu ainsi**.
Une maquette sans raison écrite n'est pas finie.
