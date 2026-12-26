# Le signe de Chjave

« Chjave » veut dire « clé » en corse. Le signe ne dessine pas une clé : il dessine ce que fait l'app.

## L'idée

Un C carré garde un petit carré violet. À droite, une porte : la seule sortie.

- Le **C** est le coffre, et l'initiale du nom.
- Le **carré violet** est le secret. C'est le même carré que dans l'interface et dans l'îlot : il part quand tu copies.
- La **porte** dit qu'un secret ne sort que par un seul endroit, quand tu le demandes.

## La construction

Tout tient sur une grille de 8 unités (`u`). Aucune courbe, aucun arrondi.

| Élément | Mesure |
| --- | --- |
| Côté du signe | 8u |
| Épaisseur du trait | 2u |
| Vide intérieur | 4u × 4u |
| Carré violet | 2u × 2u, au centre |
| Porte | 2u de haut, à droite, centrée |
| Zone de protection | 2u autour du signe |
| Taille minimale | 16 px à l'écran |

Le logotype « CHJAVE » reprend la hauteur (8u) et le trait (2u) du signe, qui en est l'initiale. Il s'emploie en grand, sur le site et les supports.

À côté du signe, le nom s'écrit en Inter SemiBold. La hauteur des capitales vaut 4u : la même que le vide du C. L'écart entre le signe et le nom vaut 2u.

## Les couleurs

Elles viennent de `design/kit.py`, comme toute l'interface. Aucune valeur n'est recopiée ici.

| Fond | C | Carré |
| --- | --- | --- |
| Clair (Lait) | Nuit | Myrte |
| Sombre (Nuit) | Lait | Lavande |
| Myrte (icône de l'app) | Lait | Lavande |
| Une seule couleur | encre | vide |

## Les fichiers

| Fichier | Usage |
| --- | --- |
| `chjave-mark.svg` | Le signe, sur fond clair |
| `chjave-mark-on-dark.svg` | Le signe, sur fond sombre |
| `chjave-mark-mono.svg` | Une seule couleur : gravure, tampon, favicon |
| `chjave-lockup.svg`, `chjave-lockup-on-dark.svg` | Le signe et le nom, texte vectorisé |
| `chjave_master.vectorcraft`, `chjave_master.pdf` | Le fichier maître : six plans de travail, avec la construction |
| `sheets/` | Les six planches en image, pour relire |
| `identity/logo/` | Le signe, le logotype et leur version empilée, en SVG et PNG : fond clair, fond sombre, noir, blanc |
| `identity/icons/` | L'icône, l'avatar et le favicon |
| `identity/color/` | Les couleurs, la gamme de violets et les courbes, en CSS et en JSON (Design Tokens) |
| `../../app/Sources/Chjave/AppIcon.icon` | L'icône de l'app, au format Icon Composer |
| `../../app/Sources/Chjave/MenuBar/StatusItem.swift` | L'icône de la barre des menus, dessinée en code : 18 pt, u = 2 pt, une forme par état (porte fermée quand c'est verrouillé, carré dans la porte pendant une synchronisation) |

## Tout refaire

```bash
python3 design/brand/build_brand.py
```

Le script lit les couleurs du kit, puis réécrit les SVG, l'icône de l'app et le fichier maître. Il demande `vectorcraft-cli` pour le fichier maître et les planches.

```bash
python3 design/brand/build_identity.py
```

Celui-ci écrit `identity/`, et les copies dont le site a besoin. Il demande `rsvg-convert` et ImageMagick.

## À vérifier avant une diffusion publique

- Le nom « Chjave » n'a pas fait l'objet d'une recherche de marque. Une recherche rapide sur le web n'a trouvé aucun produit de ce nom, ce qui ne vaut pas un dépôt à l'INPI.
- Inter et JetBrains Mono sont sous licence SIL Open Font License 1.1. Le texte de la licence est livré avec l'app.
