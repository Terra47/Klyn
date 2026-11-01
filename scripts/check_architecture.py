#!/usr/bin/env python3
"""Verifica as regras da seção 5.3 do guia master a partir do `cargo metadata`."""
import json
import subprocess
import sys

meta = json.loads(
    subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"])
)
members = set(meta["workspace_members"])
pkgs = {p["id"]: p for p in meta["packages"]}
internal = {p["name"] for i, p in pkgs.items() if i in members}
errors = []

for i in members:
    p = pkgs[i]
    deps = {d["name"] for d in p["dependencies"]}
    if p["name"] == "klyn-core" and deps & internal:
        errors.append(f"klyn-core não pode depender de crates internos: {sorted(deps & internal)}")
    # Somente o shell (klyn-desktop, em apps/desktop/src-tauri) pode depender de tauri.
    if p["name"].startswith("klyn-") and p["name"] != "klyn-desktop" and "tauri" in deps:
        errors.append(f"{p['name']} não pode depender de tauri (somente klyn-desktop)")

if errors:
    print("\n".join(errors))
    sys.exit(1)
print("arquitetura ok:", sorted(internal))
