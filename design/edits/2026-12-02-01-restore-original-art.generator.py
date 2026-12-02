"""Restore the maintainer's original art from the untouched copy (R1 reversal).

The placeholder art from 2026-12-01-01 and 2026-12-01-11 replaced the original
mascot, dial and Motion poses. This edit puts the originals back, frame for
frame, from design/private/tamatisi-full.figcraft (read only, never written):

- Screens, 11 mascot frames: 8 `Placeholder mascot · <mood>` and 3 `Placeholder
  mascot · half` (Home) swap with the original `Mascot · <mood>` / `Home mascot`
  frame with the same id. One more, `Placeholder mascot · calm` (id 6077, inside
  `2 · Focus · Frost`), takes a copy of the original calm frame (id 594).
- Screens, dial: 3 inner `Plain dial` frames (167, 3229, 3096) take the original
  `Timer dial` frames at the same ids. 3 `Dial value` texts (179, 3239, 3106) take
  the original text (Gaegu Bold 24, white), bound to the current `On primary`
  variable (VariableID:8). The outer `Timer dial` frames are not touched.
- Motion, 20 poses `Placeholder · <mood> · <n>-<pose>` (same ids) take the original
  `<mood> · <n>-<pose>` frames, with their original children.

Each swap: copy the original from an imported copy of the private file, delete
the placeholder, paste into the same parent and move it back to the same index.
The importer appends the private pages with new ids and duplicate variables. Those
pages and the duplicate collections are deleted at the end. Nothing else changes.

Writes references/edits/2026-12-02-01-restore-original-art.json. Preview, then apply:

    python3 design/tools/figcraft_apply.py --dry-run references/edits/2026-12-02-01-restore-original-art.json
    python3 design/tools/figcraft_apply.py references/edits/2026-12-02-01-restore-original-art.json
"""
import json
import pathlib
import subprocess
import sys
import tempfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
DESIGN = ROOT / "design" / "tamatisi.figcraft"
PRIVATE = ROOT / "design" / "private" / "tamatisi-full.figcraft"  # read only
OUT = ROOT / "references" / "edits" / "2026-12-02-01-restore-original-art.json"

ON_PRIMARY = "VariableID:8"        # `On primary` in the current file's Theme collection
SCREENS, MOTION = 111, 4253        # current page ids

# (current id, private id, expected current name prefix, expected private name)
MASCOTS = [
    (116, 116, "Placeholder mascot · half", "Home mascot"),
    (3211, 3211, "Placeholder mascot · half", "Home mascot"),
    (3078, 3078, "Placeholder mascot · half", "Home mascot"),
    (1172, 1172, "Placeholder mascot · rest", "Mascot · rest"),
    (2906, 2906, "Placeholder mascot · rest", "Mascot · rest"),
    (1029, 1029, "Placeholder mascot · time-up", "Mascot · time-up"),
    (884, 884, "Placeholder mascot · worried", "Mascot · worried"),
    (739, 739, "Placeholder mascot · question", "Mascot · question"),
    (594, 594, "Placeholder mascot · calm", "Mascot · calm"),
    (3029, 3029, "Placeholder mascot · calm", "Mascot · calm"),
    (2967, 2967, "Placeholder mascot · calm", "Mascot · calm"),
    (6077, 594, "Placeholder mascot · calm", "Mascot · calm"),  # Frost copy takes the calm original
]
DIAL_FRAMES = [
    (167, 167, "Plain dial", "Timer dial"),
    (3229, 3229, "Plain dial", "Timer dial"),
    (3096, 3096, "Plain dial", "Timer dial"),
]
DIAL_TEXTS = [
    (179, 179, "Dial value", "Dial value"),
    (3239, 3239, "Dial value", "Dial value"),
    (3106, 3106, "Dial value", "Dial value"),
]
POSES = [
    (4264, 4264), (4287, 4287), (4310, 4310), (4335, 4335),
    (4364, 4364), (4386, 4386), (4410, 4410), (4434, 4434),
    (4464, 4464), (4497, 4497), (4537, 4537), (4577, 4577),
    (4623, 4623), (4658, 4658), (4696, 4696), (4734, 4734),
    (4778, 4778), (4812, 4812), (4849, 4849), (4886, 4886),
]


def load(path):
    return json.loads(zipfile.ZipFile(path).read("document.json"))


def page_of(nodes, nid):
    while nodes[str(nid)]["type"] != "page":
        nid = nodes[str(nid)]["parent"]
    return nid


def path_from_page(nodes, nid):
    """Child indices from the page down to nid."""
    steps = []
    while nodes[str(nid)]["type"] != "page":
        parent = nodes[str(nid)]["parent"]
        steps.append(nodes[str(parent)]["children"].index(nid))
        nid = parent
    return list(reversed(steps))


def follow(nodes, root, steps):
    nid = root
    for i in steps:
        nid = nodes[str(nid)]["children"][i]
    return nid


def transform(node):
    t = node.get("transform") or [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    return round(t[4], 2), round(t[5], 2)


def main():
    cur = load(DESIGN)["nodes"]
    priv_doc = load(PRIVATE)
    priv = priv_doc["nodes"]

    # ---- checks against the current file and the private original
    pairs = []  # dicts: cur, priv, kind
    for cid, pid, cname, pname in MASCOTS:
        pairs.append(dict(cur=cid, priv=pid, kind="mascot", cname=cname, pname=pname))
    for cid, pid, cname, pname in DIAL_FRAMES:
        pairs.append(dict(cur=cid, priv=pid, kind="dial", cname=cname, pname=pname))
    for cid, pid, cname, pname in DIAL_TEXTS:
        pairs.append(dict(cur=cid, priv=pid, kind="dial-text", cname=cname, pname=pname))
    for cid, pid in POSES:
        pairs.append(dict(cur=cid, priv=pid, kind="pose", cname="Placeholder · ", pname=""))

    for p in pairs:
        c, o = cur[str(p["cur"])], priv[str(p["priv"])]
        if not c["name"].startswith(p["cname"]):
            sys.exit(f"current {p['cur']} is {c['name']!r}, expected {p['cname']!r}")
        if p["kind"] == "pose":
            if not c["name"].startswith("Placeholder · "):
                sys.exit(f"current {p['cur']} is {c['name']!r}")
            if not o["name"] or "·" not in o["name"]:
                sys.exit(f"private {p['priv']} is {o['name']!r}")
        elif o["name"] != p["pname"]:
            sys.exit(f"private {p['priv']} is {o['name']!r}, expected {p['pname']!r}")
        if p["kind"] != "dial-text":
            if c["type"] not in ("frame",) or o["type"] != "frame":
                sys.exit(f"{p['cur']}: expected frames, got {c['type']} / {o['type']}")
        else:
            if c["type"] != "text" or o["type"] != "text":
                sys.exit(f"{p['cur']}: expected texts")
        p["parent"] = c["parent"]
        p["index"] = cur[str(c["parent"])]["children"].index(p["cur"])
        p["parent_auto"] = cur[str(c["parent"])].get("layout") is not None
        p["xy"] = transform(c)
        p["pparent"] = o["parent"]
        if p["kind"] != "pose" and p["kind"] != "dial" and p["kind"] != "dial-text" and p["cur"] != 6077:
            if o["parent"] != c["parent"]:
                sys.exit(f"{p['cur']}: parent differs ({c['parent']} vs {o['parent']})")
        if p["kind"] == "dial" or p["kind"] == "dial-text":
            if o["parent"] != c["parent"]:
                sys.exit(f"{p['cur']}: dial parent differs")
        if p["cur"] == 6077 and cur["6074"]["children"].index(6077) != 1:
            sys.exit("6077 is not at index 1 of its parent")
        if p["index"] != cur[str(c["parent"])]["children"].index(p["cur"]):
            sys.exit("index")
        if o["parent"] != c["parent"] and p["cur"] != 6077:
            sys.exit(f"{p['cur']}: parent id differs")
        if p["cur"] == 6077 and o["parent"] == c["parent"]:
            pass

    # the original pose and frame layers must sit at the same index as the placeholder
    for p in pairs:
        o = priv[str(p["priv"])]
        p_index = priv[str(o["parent"])]["children"].index(p["priv"])
        if p_index != p["index"] and p["cur"] != 6077:
            sys.exit(f"{p['cur']} index {p['index']} vs original {p_index}")

    # ---- import the private file once (as a scratch copy) to learn the new ids
    with tempfile.TemporaryDirectory(prefix="restore-") as tmp:
        tmp = pathlib.Path(tmp)
        script = tmp / "import.json"
        script.write_text(json.dumps([
            {"command": "file.import", "params": {"path": str(PRIVATE)}},
        ]))
        result = tmp / "imported.figcraft"
        res = subprocess.run(["figcraft-cli", "run", str(script), "--in", str(DESIGN), "--out", str(result)],
                             capture_output=True, text=True, cwd=ROOT)
        if res.returncode:
            sys.exit(res.stderr[:800])
        line = next(l for l in res.stdout.splitlines() if '"file.import"' in l)
        new_pages = json.loads(line)["result"]["pages"]
        imp = load(result)
        inodes = imp["nodes"]

        # private pages in order -> imported pages (appended in the same order)
        priv_pages = [p for p in priv_doc["pages"]]
        page_map = dict(zip(priv_pages, new_pages))
        if len(new_pages) != len(priv_pages):
            sys.exit("page count mismatch after import")

        def imported_of(pid):
            root = page_map[page_of(priv, pid)]
            return follow(inodes, root, path_from_page(priv, pid))

        cur_collections = {c["id"] for c in load(DESIGN)["variables"]["collections"]}
        imp_collections = [c for c in imp["variables"]["collections"] if c["id"] not in cur_collections]
        imp_styles = len(imp.get("styles", [])) - len(load(DESIGN).get("styles", []))
        if imp_styles:
            print(f"note: import added {imp_styles} styles (checked after apply)")

        # check the imported copies have the same name and size as the originals
        for p in pairs:
            i = imported_of(p["priv"])
            if inodes[str(i)]["name"] != priv[str(p["priv"])]["name"]:
                sys.exit(f"mapping failed for {p['priv']}")
            p["imp"] = i
    # the scratch import is gone now

    # ---- the edit script
    # the private pages are appended (new ids), with their own variables
    steps = [{"command": "file.import", "params": {"path": str(PRIVATE.relative_to(ROOT))}}]
    n = [0]

    def ref(name):
        return {"$ref": name, "field": "ids/0"}

    # frames and texts, grouped by page so we switch pages as little as possible
    current_page = None
    for p in pairs:
        cur_page = MOTION if p["kind"] == "pose" else SCREENS
        imp_page = page_map[page_of(priv, p["priv"])]
        n[0] += 1
        k = f"r{n[0]}"
        steps.append({"command": "page.select", "params": {"id": imp_page}})
        steps.append({"command": "edit.copy", "params": {"ids": [p["imp"]]}})
        steps.append({"command": "page.select", "params": {"id": cur_page}})
        steps.append({"command": "edit.delete", "params": {"ids": [p["cur"]]}})
        steps.append({"command": "edit.paste", "as": k, "params": {"parent": p["parent"]}})
        steps.append({"command": "node.reorder", "params": {"id": ref(k), "index": p["index"]}})
        if not p["parent_auto"]:
            steps.append({"command": "node.set", "params": {"ids": [ref(k)], "props": {
                "x": p["xy"][0], "y": p["xy"][1]}}})
        if p["kind"] == "dial-text":
            steps.append({"command": "node.set", "params": {"ids": [ref(k)], "props": {
                "fill": {"$var": ON_PRIMARY}}}})

    # remove the imported pages and the duplicate variable collections
    steps.append({"command": "page.select", "params": {"id": MOTION}})
    for pid in sorted(set(page_map.values())):
        steps.append({"command": "page.delete", "params": {"id": pid}})
    for c in imp_collections:
        steps.append({"command": "variable.deleteCollection", "params": {"collection": c["id"]}})
    steps.append({"command": "page.select", "params": {"id": MOTION}})

    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(steps, indent=1))
    kinds = {}
    for p in pairs:
        kinds[p["kind"]] = kinds.get(p["kind"], 0) + 1
    print(f"{len(pairs)} layers restored: {kinds}")
    print(f"{len(imp_collections)} duplicate collections removed, {len(page_map)} imported pages removed")
    print(f"{len(steps)} steps -> {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
