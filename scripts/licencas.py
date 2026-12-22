"""Gera LICENCAS-TERCEIROS.md com as dependências que entram no executável."""

import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"

metadata = json.loads(
    subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET], cwd=ROOT
    )
)
packages = {p["id"]: p for p in metadata["packages"]}
nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}

# Só dependências normais: as de compilação e de teste não são distribuídas.
pending, used = list(metadata["workspace_members"]), set()
while pending:
    current = pending.pop()
    if current in used:
        continue
    used.add(current)
    pending += [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

listed, texts = [], {}
for package in sorted((packages[i] for i in used if packages[i]["source"]), key=lambda p: p["name"]):
    label = f"{package['name']} {package['version']}"
    listed.append(f"| {label} | {package['license'] or 'ver texto'} | {package['repository'] or ''} |")
    folder = Path(package["manifest_path"]).parent
    names = ("licen", "copying", "notice", "ofl", "ufl")
    for file in sorted(folder.rglob("*")):
        if file.is_file() and file.name.lower().startswith(names) and file.suffix.lower() in ("", ".txt", ".md"):
            text = file.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
            texts.setdefault(text, set()).add(label)

lines = [
    "# Licenças de terceiros",
    "",
    "O executável do Maré inclui as bibliotecas abaixo. Gerado por `scripts/licencas.py`.",
    "",
    "| Biblioteca | Licença | Origem |",
    "| --- | --- | --- |",
    *listed,
    "",
    "## Textos",
]
for text, owners in texts.items():
    lines += ["", f"### {', '.join(sorted(owners))}", "", "````text", text, "````"]
(ROOT / "LICENCAS-TERCEIROS.md").write_text("\n".join(lines) + "\n", "utf-8", newline="\n")
print(f"{len(listed)} bibliotecas, {len(texts)} textos")
