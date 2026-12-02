# design/ — notes for agents

The root [AGENTS.md](../AGENTS.md) applies here too. This folder's guide for
people is [README.md](README.md).

- `tokens.json` is the source of truth. If a value changes, update the FigCraft
  variables with an edit script and update `README.md` in the same change.
- `icons/*.svg` are generated. To change an icon, edit
  its centrelines in `tools/brush.py` (or the spec in
  `tools/normalise_traces.py`), then run `bun run icons`. Review the result with
  `python3 design/tools/svgtools.py sheet OUT.png 96 EDE8E6 design/icons/*.svg`.
  See [../docs/workflows/icons.md](../docs/workflows/icons.md).
- `tamatisi.figcraft`: change it only through `tools/figcraft_apply.py` with a
  new script in `edits/`. Never while FigCraft is running. See
  [../docs/workflows/figcraft-edit.md](../docs/workflows/figcraft-edit.md).
- Commit `design/tamatisi.figcraft` only at the end of a milestone, in its own
  commit. Previews and generated edit JSON stay local.
- `traces/` and `illustrations/` hold the maintainer's original art and are
  committed. `private/` is a local backup of the design file and is git-ignored.
- Never replace, restyle or "improve" the original art; match it exactly.
- Look at a render before you call a visual change done.
