# Editing the FigCraft file

`design/tamatisi.figcraft` is edited with scripts, so every change is a
reviewable file in `design/edits/`.

## Steps

1. **Check FigCraft is closed.** `pgrep -x figcraft` must print nothing. The
   app may hold unsaved changes, and FigCraft refuses to save over a file that
   changed on disk.
2. **Find what to change.** List pages and frames, or find layers:
   ```bash
   figcraft-cli info design/tamatisi.figcraft
   figcraft-cli commands | less          # every command and its parameters
   ```
   For layer ids, run a script with `node.find` (by `name`, `type` or `text`).
3. **Write the generator** as `design/edits/YYYY-MM-DD-NN-description.generator.py`.
   It writes its JSON to `references/edits/YYYY-MM-DD-NN-description.json`.
4. **Preview it:**
   ```bash
   python3 design/tools/figcraft_apply.py --dry-run design/edits/<file>.json
   ```
   Look at the PNGs it writes to `references/previews/`.
5. **Apply it:**
   ```bash
   python3 design/tools/figcraft_apply.py design/edits/<file>.json
   ```
   The current file is backed up to `references/backups/` first.
6. **Log it** in `design/edits/README.md`, and in `docs/decisions.md` if it
   was a design decision.

## Script format

A JSON array of steps, run as one all-or-nothing undo step:

```json
[
  {"command": "page.select", "params": {"index": 1}},
  {"command": "node.find", "as": "row", "params": {"name": "Task 2 (hover)", "type": "frame"}},
  {"command": "node.set", "params": {"ids": {"$ref": "row", "field": "ids"}, "props": {"fill": {"$var": "Paper"}}}}
]
```

- `"as": "name"` names a step's result. `{"$ref": "name"}` uses its id;
  `{"$ref": "name", "field": "ids/0"}` picks a field from the result.
- `{"$var": "Ink"}` binds a colour to a variable instead of a raw hex.
- Pages are selected by index, in the order `page.list` returns them: 0 Icons,
  1 Screens, 2 Foundations, 3 Pill. `page.add` puts a new page at the end.

## Gotchas

| Problem | Fix |
|---|---|
| Resizing an instance doesn't scale its contents | Use `transform.scale` with a `factor` |
| `style.detach` fails with "`which` must be a string" | Pass `"which": "text"` (or `fill`, `stroke`, …) |
| `node.find` returns more than you meant | `name` matches substrings. Add `type`, or `root` to search inside one frame |
| An imported SVG icon comes in black | FigCraft has no `currentColor`. Replace it with a hex before importing |
| Text renders in the wrong font | The font must be installed on the system (e.g. `~/.local/share/fonts`) before FigCraft can use it |
| New layers in an auto-layout frame land at the end | `node.reparent` with `"index": 0` moves one to the start |
| Text keeps its text style when you change the font | `style.detach` first, then set `fontFamily`/`fontStyle` |
| A whole script was rolled back | One step failed. The output names the step; nothing was changed |
