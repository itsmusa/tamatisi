# Epic R: Repo cleanup (milestone M-0)

No app code changes here. Do R1, R3, R4, R5, R6 in that order. R2 waits for
the maintainer's explicit approval.

Background: the repo is public. `design/tamatisi.figcraft` on GitHub already
contains the Home half-face mascot and the dial art, which follow third-party
mock-ups. The local file has more (mascot moods on 8 screens, the Motion page).
Edit scripts in `design/edits/` total about 21 MB of generated JSON. Several
asset files are unused.

---

## R1 · Take the mascot and dial art out of the tracked design file · M

**Depends on:** nothing. **Milestone:** M-0.

**Story:** As the maintainer of a public repo, I want no third-party-derived
art in anything that can be committed, so that the repo only publishes our
own work.

**Read first:** `docs/workflows/figcraft-edit.md`, `design/edits/2026-11-30-11-pill-glass-handdrawn.generator.py`
(brush helpers for FigCraft), `design/tools/brush.py`, `.githooks/pre-commit`.

**Where the art is (checked 2026-12-01):**

| Page (index) | Layers | Count |
|---|---|---|
| Screens (1) | frames named `Mascot · calm`, `· question`, `· worried`, `· time-up`, `· rest` inside each running screen's `Content` | 8 |
| Screens (1) | frame `Home mascot` (the big half-face) in screens 1, 15, 16 | 3 |
| Screens (1) | outer frame `Timer dial` → inner frame `Timer dial` (the art) + text `Dial value` ("25 min"), in screens 1, 15, 16 | 3 outer + 3 inner |
| Motion (4) | imported pose frames named `<mood> · <n>-<pose>` (e.g. `calm · 2-breathe`) inside `Mood · …` rows | 20 |

**Acceptance criteria**
1. `design/private/` exists, is listed in `.gitignore` and in the pre-commit hook's blocked paths, and holds `tamatisi-full.figcraft`, an untouched copy of the design file made before any change.
2. In the tracked `design/tamatisi.figcraft`, every layer in the table above is replaced:
   - each `Mascot · <mood>` → a frame `Placeholder mascot · <mood>` of the same size (260 × ~281) drawn with brush shapes as an **outline tomato (no fill)**: a Primary pen ring with a Primary-soft echo, two Ink leaves, and a simple face per mood: calm (two dot eyes, a soft wavy mouth), question (a hand-drawn "?"), worried (slanted brows, small round mouth), time-up (open smile), rest (two closed-eye arcs). Same position in the `Content` column;
   - each `Home mascot` → `Placeholder mascot · half` (the calm placeholder, scaled and cropped at the left edge like the original);
   - each inner `Timer dial` art frame → `Plain dial`: a Primary pen circle (~120 px) with tick marks drawn as short pen strokes; the `Dial value` text stays, set to Montserrat ExtraBold 24 (P10) and recoloured to the Primary deep variable (it was white on the old red art), centred in the circle;
   - the Motion page's 20 imported poses → placeholder poses with the same names prefixed `Placeholder ·`, showing the transform-based motion (squash, leaf tilt, blink) described in [epic-M-mascot.md](epic-M-mascot.md).
3. A search of the tracked file for `Mascot ·`, `Home mascot`, and frames whose names start with `calm ·`, `question ·`, `worried ·`, `time-up ·`, `rest ·`, or the inner `Timer dial` art, returns nothing.
4. The pre-commit hook blocks a commit when the staged `design/tamatisi.figcraft` still contains any of those names (only when `figcraft-cli` is installed; otherwise it prints a warning and allows the commit).
5. Generators `2026-11-30-08-home-states.generator.py` and `2026-11-30-16-motion-page.generator.py` exit immediately with the message "historical: imports third-party-derived art; do not re-run" before doing anything.
6. Every page is rendered and looked at; the placeholder reads as a friendly tomato at 260 px and at 112 px.

**Steps**
1. `pgrep -x figcraft` must print nothing. If it prints, stop and ask the maintainer to close FigCraft.
2. `mkdir -p design/private && cp design/tamatisi.figcraft design/private/tamatisi-full.figcraft`. Add `/design/private/` to `.gitignore` under the "Art that closely follows the third-party mock-ups" block. Add `design/private/` to the `grep -E` pattern in `.githooks/pre-commit`.
3. Write `design/edits/2026-12-01-01-placeholder-art.generator.py` (use today's date and the next free number if different). Reuse the helpers from the edit 11 generator: `frame`, `text`, `vector`, `brush.dot`, `brush.stroke_outline`, `pen_capsule`. Add:
   - `placeholder(parent, mood, w)`: body blob centred, outline, echo, leaves (two `brush.blob` leaf shapes), face per mood;
   - for each layer in the table: `node.find` it (by exact name; check the result count matches the table), read its parent, index and position with `node.get`, delete it, create the placeholder at the same parent, index and position.
   Write the JSON to `references/edits/` (create the folder).
4. `python3 design/tools/figcraft_apply.py --dry-run references/edits/<file>.json`; open `references/previews/*-screens.png` and `*-motion.png`; adjust until it looks right; then apply without `--dry-run`.
5. Run the search from criterion 3 with a small `figcraft-cli run` script; it must return `total: 0` for every name.
6. Extend `.githooks/pre-commit`: after the existing path check, if `git diff --cached --name-only` contains `design/tamatisi.figcraft` and `command -v figcraft-cli` succeeds, export the staged blob (`git show :design/tamatisi.figcraft > "$tmp"`), run the same search script against it, and `exit 1` with a clear message if any total is not 0.
7. Add the early exit to generators 08 and 16 (first lines after the docstring: `raise SystemExit("historical: imports third-party-derived art; do not re-run")`).
8. Log the edit in `design/edits/README.md`; add a row to `docs/decisions.md` ("Placeholder art replaces third-party-derived mascot and dial art in the tracked design file").

**Verify**
- `git check-ignore design/private/tamatisi-full.figcraft` prints the path.
- Search script: every total is 0.
- Hook test in a scratch clone, never in the real repo: `git clone . /tmp/tamatisi-hooktest && cd /tmp/tamatisi-hooktest && git config core.hooksPath .githooks`, copy in the changed hook, then (a) `cp <repo>/design/private/tamatisi-full.figcraft design/tamatisi.figcraft && git add design/tamatisi.figcraft && sh .githooks/pre-commit; echo $?` → prints a refusal and `1`; (b) copy the cleaned file instead → `0`. Delete the scratch clone afterwards.
- Renders of Screens, Pill and Motion pages look right.

**Pitfalls**
- Never re-import anything from `design/illustrations/` or `design/private/`.
- `node.find` matches substrings: "Timer dial" matches both the outer and inner frames. Select the inner one by checking that its parent is also named `Timer dial`.
- Do not commit the design file now; R4 says when.

---

## R2 · Remove the published art from git history · M · ⛔ approval required

**Depends on:** R1. **Milestone:** M-0 (only with approval).

**Story:** As the maintainer, I want the art that is already on GitHub gone
from the history too, so that cloning the repo cannot recover it.

**Acceptance criteria**
1. **Before anything else**, ask the maintainer in plain words and wait for an explicit yes:
   "Rewriting history removes every old version of `design/tamatisi.figcraft` from the repo and needs a force-push to `main`. Existing clones and forks keep the old history; anyone with a clone must re-clone; open pull requests will break; GitHub may show cached copies until its support purges them. Shall I go ahead?"
   Without a yes, set R2 to `deferred` in the tracker and stop.
2. With a yes: history contains no version of `design/tamatisi.figcraft` older than the cleaned one; `main` on GitHub points to the rewritten history.
3. `docs/decisions.md` has a row with the date, the reason, and the old and new head commit ids.

**Steps (only after a yes)**
1. Make sure R1 is committed (cleaned design file, hook, `.gitignore`) and that `git status` is clean. If there are uncommitted changes, stop and ask the maintainer what to do with them.
2. Check `git filter-repo --version`. If it is missing, stop and ask the maintainer to install it. Do not install it yourself.
3. Back up the cleaned file: `cp design/tamatisi.figcraft /tmp/tamatisi-clean.figcraft` (it is also in `design/private/` as the full version; this is the clean one).
4. Make a fresh mirror: `git clone --mirror "$(git remote get-url origin)" /tmp/tamatisi-rewrite.git && cd /tmp/tamatisi-rewrite.git`.
5. Remove the file from every commit: `git filter-repo --path design/tamatisi.figcraft --invert-paths`. Note the new head: `git rev-parse main`.
6. Ask the maintainer once more, right before pushing: "Ready to force-push the rewritten history to GitHub?" Only on a yes: `git push --force --mirror`.
7. Back in the working copy: `git fetch origin && git reset --hard origin/main` (the working tree was clean in step 1, so nothing is lost). Copy `/tmp/tamatisi-clean.figcraft` back to `design/tamatisi.figcraft`, commit it alone ("Re-add design file without third-party-derived art"), and ask the maintainer to push.
8. Tell the maintainer how to ask GitHub to purge cached views: GitHub Support, "Remove data from a repository", listing the old commit ids from `git log` before the rewrite.
9. Add the `docs/decisions.md` row (date, reason, old head, new head).

**Verify**
- `git log --all --oneline -- design/tamatisi.figcraft` lists only the new commit.
- A fresh clone's design file passes R1's search.

---

## R3 · Edit-script hygiene · S

**Depends on:** nothing. **Milestone:** M-0.

**Story:** As a contributor, I want the design edit log small and honest, so
that cloning is fast and nobody re-runs a script that no longer fits the file.

**Acceptance criteria**
1. `.gitignore` ignores generated edit JSON: add `/design/edits/*.json` and re-include the hand-written ones with `!/design/edits/2026-11-30-0[2-7]-*.json`. The already-tracked `2026-11-30-01-home-rebuild.json` stays tracked (ignore rules do not untrack files).
2. Generators from now on write their JSON to `references/edits/` (git-ignored) instead of next to themselves. Change the `OUT = …` line in every existing generator to `ROOT / "references" / "edits" / (Path(__file__).stem.replace(".generator", "") + ".json")` and create the folder if missing.
3. `design/edits/README.md` gains a short section: "Generators are the record. Their JSON is rebuilt on demand in `references/edits/`. Scripts are historical: node ids refer to the file as it was. Edits 01 and 03 read `/tmp` paths that no longer exist. Edits 08 and 16 must not be re-run (R1)."
4. `docs/workflows/figcraft-edit.md` step 3 says to write a generator and where its JSON goes.

**Verify**
- `git status --short design/edits` shows no `.json` files after running any generator.
- `git check-ignore -v design/edits/2026-11-30-14-screens-glass.json` names the new rule; `git check-ignore design/edits/2026-11-30-05-dial-font-gaegu.json` prints nothing.

---

## R4 · Design file commit policy · S

**Depends on:** R1. **Milestone:** M-0.

**Story:** As the maintainer, I want the 15 MB design file committed rarely,
so that the repo history stays small.

**Acceptance criteria**
1. `CONTRIBUTING.md`, `AGENTS.md` and `design/AGENTS.md` each contain: "Commit `design/tamatisi.figcraft` only at the end of a milestone, in its own commit. Previews and generated edit JSON stay local."
2. `.githooks/pre-commit` prints a warning (exit 0) when `design/tamatisi.figcraft` is staged together with any file under `src/`.

**Verify:** stage a dummy change to both in a scratch clone; the hook warns and allows the commit.

---

## R5 · Remove unused files · S

**Depends on:** nothing. **Milestone:** M-0.

**Story:** As a contributor, I want only files that something uses, so that the
repo is easy to understand.

**Acceptance criteria**
1. Removed: `assets/icons/source/` (`icon-full.svg`, `icon-tiny.svg`, `icon-1024.png`) and `assets/icons/icon.png`. `assets/icons/tray.png` stays (used by `tray.rs`).
2. Removed: `design/icons/sprite.svg` and `design/tools/build_sprite.py`. The `icons` script in `package.json` no longer calls it.
3. Removed: `assets/fonts/Gaegu-Bold.ttf` and `assets/fonts/LICENSE-Gaegu.txt`. In `design/tokens.json`: `font.family.hand` is removed; `typography.dial` is `{"fontFamily": "{font.family.display}", "fontWeight": "{font.weight.extrabold}", "fontSize": "24px", "lineHeight": "28px", "letterSpacing": "0"}` with description "Dial duration. Montserrat since the hand font was dropped (P10)".
4. Every mention is updated: `AGENTS.md`, `design/AGENTS.md`, `design/README.md` (Type section, Icons section, tools table), `docs/workflows/icons.md`, `design/tools/build_icon_page.py` (if it mentions the sprite).
5. `CHANGELOG.md` → Unreleased → **Removed** lists the files and why. The earlier "Added" lines for the sprite and Gaegu are edited to drop them (they were never released).
6. `bun run check` passes.

**Verify**
- `rg -n "sprite|Gaegu|icon-full|icon-tiny|icon-1024|icon\.png|font\.family\.hand" --glob '!docs/plans/**' --glob '!design/edits/**' --glob '!docs/decisions.md' --glob '!CHANGELOG.md'` finds nothing.
- `bun run icons` still works.

---

## R6 · Trim `package.json` · S

**Depends on:** R5. **Milestone:** M-0.

**Acceptance criteria**
1. `"type": "module"` and the `"start"` script are removed. `"private": true`, `"name"`, `"version"` and the other scripts stay.
2. `README.md` and `AGENTS.md` mention no removed script.

**Verify:** `bun run check`, `bun run dev` (start and close), `bun run icons`, `bun run design:render` all still work.
