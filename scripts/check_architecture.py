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

SHELLS = {"klyn-desktop", "klyn-launcher"}
NETWORK_ALLOWED = {"klyn-distribution", "klyn-launcher"}
NETWORK = {"ureq", "reqwest", "hyper", "hyper-util", "rustls", "native-tls", "openssl", "h2", "curl", "isahc", "attohttpc", "surf", "minreq"}

for i in members:
    p = pkgs[i]
    deps = {d["name"] for d in p["dependencies"]}
    if p["name"] == "klyn-core" and deps & internal:
        errors.append(f"klyn-core não pode depender de crates internos: {sorted(deps & internal)}")
    # Somente os shells (klyn-desktop e klyn-launcher) podem depender de tauri.
    if p["name"].startswith("klyn-") and p["name"] not in SHELLS and "tauri" in deps:
        errors.append(f"{p['name']} não pode depender de tauri (somente {sorted(SHELLS)})")
    # Rede: só klyn-distribution pode declarar uma biblioteca de rede.
    if p["name"] != "klyn-distribution" and deps & NETWORK:
        errors.append(f"{p['name']} não pode depender de bibliotecas de rede: {sorted(deps & NETWORK)}")

# O aplicativo principal não alcança klyn-distribution nem bibliotecas de rede, nem indiretamente.
# A análise vale para as plataformas suportadas: o tauri usa reqwest só em Android e iOS.
for target in ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"):
    tmeta = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]
        )
    )
    tpkgs = {p["id"]: p for p in tmeta["packages"]}
    nodes = {n["id"]: n for n in tmeta["resolve"]["nodes"]}
    for i in members:
        name = tpkgs[i]["name"]
        if name in NETWORK_ALLOWED:
            continue
        seen, stack = set(), [i]
        while stack:
            cur = stack.pop()
            if cur in seen:
                continue
            seen.add(cur)
            stack.extend(d["pkg"] for d in nodes[cur]["deps"])
        bad = {tpkgs[x]["name"] for x in seen} & (NETWORK | {"klyn-distribution"})
        if bad:
            errors.append(f"{name} alcança código de rede em {target}: {sorted(bad)}")

if errors:
    print("\n".join(errors))
    sys.exit(1)
print("arquitetura ok:", sorted(internal))
