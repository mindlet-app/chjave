"""Assemble toutes les planches dans UN fichier : design/chjave.figcraft, une page par planche.

    python3 build_all.py            # écrit chjave.figcraft et out/pages/<page>.png
    python3 build_all.py --no-png   # le fichier seulement (plus rapide)

Chaque planche reste définie dans son board_*.py (pour itérer section par section).
Ce script ne fait que les réunir.
"""
import importlib
import json
import os
import re
import subprocess
import sys

from kit import BOARD_BG, HERE, OUT

PAGES = [  # (nom de la page, module, ce qu'elle contient)
    ("00 Fondations", "board_fondations"),
    ("01 Mac · Fenêtre flottante", "board_mac_panel"),
    ("02 Mac · Application", "board_mac_app"),
    ("03 Ligne de commande", "board_cli"),
    ("04 iPhone", "board_ios"),
    ("06 Installation", "board_installation"),
]
DOC = os.path.join(HERE, "chjave.figcraft")


def architecture_node():
    import build_mockups as bm
    w, h, kids = bm.architecture()
    return bm.F(0, 0, w, h, "Architecture", kids, stroke=None)


def main(png=True):
    cmds, names, missing = [], [], []
    for name, module in PAGES:
        if not os.path.exists(os.path.join(HERE, module + ".py")):
            missing.append(name)
            continue
        try:
            node = importlib.import_module(module).make()["node"]
        except Exception as e:  # planche en cours d'écriture : on assemble le reste
            missing.append(f"{name} ({type(e).__name__} : {e})")
            continue
        cmds.append({"command": "page.add" if names else "page.rename", "params": {"name": name}})
        cmds.append({"command": "page.setBackground", "params": {"color": BOARD_BG}})
        cmds.append({"command": "node.create", "params": node})
        names.append(name)
    cmds.append({"command": "page.add", "params": {"name": "05 Architecture"}})
    cmds.append({"command": "page.setBackground", "params": {"color": "#F5F3EC"}})
    cmds.append({"command": "node.create", "params": architecture_node()})
    names.append("05 Architecture")
    cmds.append({"command": "page.select", "params": {"index": 0}})

    script = os.path.join(OUT, "chjave.script.json")
    with open(script, "w") as f:
        json.dump(cmds, f, ensure_ascii=False)
    r = subprocess.run(["figcraft-cli", "run", script, "--out", DOC], capture_output=True, text=True)
    bad = [line for line in r.stdout.splitlines() if '"ok":false' in line]
    if r.returncode or bad:
        print((r.stdout + r.stderr)[-1800:], file=sys.stderr)
        raise SystemExit("FigCraft a refusé le fichier")
    os.remove(script)
    print(DOC)
    if png:
        d = os.path.join(OUT, "pages")
        os.makedirs(d, exist_ok=True)
        for name in names:
            slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
            out = os.path.join(d, slug + ".png")
            subprocess.run(["figcraft-cli", "render", DOC, "--page", name, "--out", out], check=True, capture_output=True)
            print(out)
    for name in missing:
        print("pas encore là :", name)


if __name__ == "__main__":
    main(png="--no-png" not in sys.argv)
