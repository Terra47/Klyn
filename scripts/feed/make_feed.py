#!/usr/bin/env python3
"""Gera o feed.json do launcher a partir de pacotes zip já construídos.

Cada pacote entra com o tamanho e o SHA-256 calculados aqui, nunca digitados à mão.
Uso:
  make_feed.py --version 0.10.3 --min-launcher 0.10.3 --news docs/distribution/news.json \
      --target windows-x86_64=klyn-0.10.3-windows-x64.zip=klyn-desktop.exe \
      --base-url https://github.com/Terra47/Klyn/releases/download/v0.10.3 --out feed.json
"""
import argparse
import hashlib
import json
import os
import sys


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", required=True)
    ap.add_argument("--min-launcher", required=True)
    ap.add_argument("--base-url", required=True)
    ap.add_argument("--news", required=True)
    ap.add_argument("--target", action="append", required=True,
                    help="CHAVE=ARQUIVO.zip=EXECUTAVEL, por exemplo windows-x86_64=a.zip=klyn-desktop.exe")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    if not args.base_url.startswith("https://"):
        sys.exit("o endereço base precisa ser HTTPS")
    targets = {}
    for spec in args.target:
        try:
            key, path, exe = spec.split("=", 2)
        except ValueError:
            sys.exit(f"alvo inválido: {spec}")
        if not os.path.isfile(path):
            sys.exit(f"não achei o pacote {path}")
        targets[key] = {
            "url": f"{args.base_url.rstrip('/')}/{os.path.basename(path)}",
            "sha256": sha256_of(path),
            "size_bytes": os.path.getsize(path),
            "executable": exe,
        }
    with open(args.news, encoding="utf-8") as f:
        news = json.load(f)
    feed = {
        "latest_version": args.version,
        "min_launcher_version": args.min_launcher,
        "targets": targets,
        "news": news,
    }
    with open(args.out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(feed, f, indent=2, ensure_ascii=False)
        f.write("\n")


if __name__ == "__main__":
    main()
