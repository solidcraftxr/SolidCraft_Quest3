#!/usr/bin/env python3
"""Checks that the names and files `crates/vr-ui/AGENTS.md` points at still exist.

Every `backticked` name in the map is looked for in the VR sources: first as written, then as
its last `::` segment as a whole word. Every file named in the map's "File(s)" column is looked
for on disk. Prints what was not found and exits 1 if anything is missing, so a rename or a
deletion that leaves the map stale is seen. Run it from anywhere:

    python crates/vr-ui/.claude/skills/vr-build-install/scripts/check-map.py
"""
import io
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), *[".."] * 6))
MAP = os.path.join(ROOT, "crates", "vr-ui", "AGENTS.md")
SHORT = {"vr-ui/": "crates/vr-ui/src/", "vr/": "crates/vr/src/", "xr/": "crates/xr/src/", "ui/": "crates/ui-egui/src/", "app/": "apps/solidcraft-headset/src/"}
SOURCES = ["crates/vr-ui/src", "crates/vr/src", "crates/xr/src", "crates/ui-egui/src", "apps/solidcraft-headset/src"]
# Not names in the code: text keys, ids, shell, prose examples.
SKIP = re.compile(r"^(vr\.|prefs\.vr\.|grep |cargo |bash |tune\.json|//!|STAGE:|\.\.\.|…)")


def sources():
    text = []
    for folder in SOURCES:
        for base, _, files in os.walk(os.path.join(ROOT, folder)):
            for name in files:
                if name.endswith(".rs"):
                    text.append(io.open(os.path.join(base, name), encoding="utf-8", errors="replace").read())
    return "\n".join(text)


def found(token, code):
    token = token.split("…")[0].strip().replace("\\|", "|")
    if not token or token in code:
        return True
    # Without its arguments or a trailing wildcard (`set_size(app, …)`, `CAROUSEL_*`).
    head = re.split(r"[(*]", token)[0].strip()
    last = re.split(r"::|\.", head)[-1].rstrip("!")
    if not last:
        return True
    if token.endswith("*"):
        return last in code
    return re.search(r"\b" + re.escape(last) + r"\b", code) is not None


def file_exists(name):
    for short, long in SHORT.items():
        if name.startswith(short):
            return os.path.exists(os.path.join(ROOT, long + name[len(short):]))
    if "/" in name:
        return os.path.exists(os.path.join(ROOT, name))
    return os.path.exists(os.path.join(ROOT, "crates/vr-ui/src", name))


def main():
    code = sources()
    missing = []
    for number, line in enumerate(io.open(MAP, encoding="utf-8").read().splitlines(), 1):
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", line)] if line.startswith("|") else []
        if len(cells) >= 5 and not set(cells[2]) <= set("-: "):
            for name in re.split(r",\s*", cells[2]):
                if name.endswith(".rs") and not file_exists(name):
                    missing.append((number, "file", name))
        for token in re.findall(r"`([^`]+)`", line):
            if SKIP.match(token) or token.endswith((".rs", ".md", ".json", ".sh", "/")) or " " in token and "(" not in token and "=" not in token and "::" not in token and "{" not in token:
                continue
            if not found(token, code):
                missing.append((number, "name", token))
    for number, kind, what in missing:
        print(f"AGENTS.md:{number}: {kind} not found: {what}")
    print(f"map check: {len(missing)} missing")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
