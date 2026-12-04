# Epic M: Mascot and motion (milestones M-B, M-F)

The mascot in this release is a **placeholder drawn in code** with our own
brush (P1). It must never be traced from, or derived from, the art in
`design/illustrations/` or `design/private/`. Original art can replace it later
(M1) through the same API.

---

## M0 · Placeholder mascot · M

**Depends on:** F3. **Milestone:** M-B.

**Story:** As a user, I want a friendly tomato that shows how the timer feels,
so that the state reads at a glance, without using anyone else's art.

**Read first:** the placeholder R1 put on the Screens and Motion pages (the
design reference for this story); `src/ui/brush.rs`.

**Acceptance criteria**
1. `src/ui/mascot.rs`: `pub enum Mood { Calm, Question, Worried, TimeUp, Rest }` and `pub fn paint(painter: &Painter, rect: Rect, mood: Mood, pose: Pose, look: Look)` where `pub struct Pose { squash: f32, leaf_tilt_deg: f32, eye_open: f32, face_dy: f32 }` and `Pose::REST` is the still pose.
2. Drawing, inside `rect` (designed at 260 × 281 and scaled to fit):
   - body: an **outline only, never filled**: a hand-drawn Primary pen ring (width 4.0 at 260 px, scaled; measured from the design) around a slightly flattened circle (seed fixed per mood), with a thinner Primary-soft echo offset 4 px down-right on the right half; the window shows through inside;
   - two Ink leaves at the top (`brush::blob` leaf shapes), rotated by `leaf_tilt_deg` around the stem point;
   - face, Ink, scaled vertically by `eye_open` for the eyes and offset by `face_dy`:
     - Calm: two dot eyes, a soft wavy mouth;
     - Question: a hand-drawn "?" instead of the face;
     - Worried: two slanted brows, dot eyes, a small round mouth, three short "sweat" strokes beside the head;
     - TimeUp: arched happy eyes, an open smile, two small hearts beside the head (Primary soft);
     - Rest: two closed-eye arcs, a small "ɛ"-like mouth, two music notes (Primary soft).
   - The whole figure is scaled around the bottom centre by `(1 + squash × 0.5, 1 − squash)`.
3. `pub fn paint_half(painter, window_rect, look)`: the Calm figure at 1.35× scale (`HALF_SCALE`; at 1.9× it overlaps the content column at x 188, as R1 found in the design), positioned so its left third is outside the window (clipped), centred vertically in the content area — the Home "half-face".
4. Shapes are cached through `brush::ShapeCache`; a still mascot rebuilds nothing per frame.
5. In `Look::Solid` the same colours are used (they are opaque already).

**Tests:** every mood paints without panic at 260 and 112 px; the bounding box of every mood at `Pose::REST` fits 260 × 281; cache hit on the second paint.

**Verify:** the debug gallery (F6) shows all moods; compare with the placeholder on the Screens page.

---

## M1 · Mascot sprite sheets from original art · M · deferred

**Not part of this release.** Start only when the maintainer says original
mascot art exists and may be published. The art in `design/illustrations/`
and `design/private/` must never be used.

When picked up: render each mood's 40 frames (2× scale) from the original art
into one PNG atlas plus a JSON (frame size, count, frame ms) under
`assets/mascot/`, and make `mascot::paint` draw from the atlas, keeping the
same API.

---

## M2 · Mascot playback and triggers · M · dropped

**Depends on:** M0, T2, S1. **Milestone:** M-F.

**Story:** As a user, I want the mascot to react once when something changes,
so that the state is clear without constant motion.

**Read first:** FigCraft Motion page (placeholder poses after R1); [tokens.md](tokens.md) motion.

**Acceptance criteria**
1. `mascot::Clip { mood, started: Instant }` in `UiState`. `fn pose_at(mood, t: f32) -> Pose` (t in seconds since start) returns the pose for a 2 s clip (`motion::MASCOT_CLIP`) built from four keys eased with smoothstep:

   | Mood | 0 s | 0.4 s | 0.8–0.95 s | 1.4 s | 2.0 s |
   |---|---|---|---|---|---|
   | Calm | rest | breathe in: squash −0.03, leaves +4° | blink: eye_open 0.1 | settle: squash +0.01, leaves −2° | rest |
   | Question | rest | tilt left: leaves −8°, face_dy −2 | tilt right: leaves +8° | pop: squash −0.05 | rest |
   | Worried | rest | cringe: squash +0.06, eye_open 0.6 | shiver: leaves ±6° alternating every 0.1 s | settle | rest |
   | TimeUp | rest | crouch: squash +0.08 | jump: squash −0.10, face_dy −6 | land: squash +0.04 | rest |
   | Rest | rest | inhale: squash −0.04, face_dy −3 | hum: leaves +5°, eye_open 1.0 | settle | rest |

   After 2 s the pose is `Pose::REST` and stays.
2. Triggers (detected by comparing this frame's snapshot with the last one): Calm when Focus starts running or resumes; Question when Focus pauses; Worried when `warn` turns true; TimeUp when Break · Ready begins (phase end) — together with T4's flash; Rest when the break starts running. A new trigger replaces the running clip.
3. While a clip plays, the UI requests repaints every 50 ms; otherwise the normal 250 ms cadence.
4. With `settings.reduce_motion`, no clip plays (always `Pose::REST`), and fades and flashes use `motion::MICRO`.

**Update 2026-12-03:** the mascot now loops each mood's 2 s key-pose timeline
continuously while it is painted. This supersedes acceptance criteria 1–3:
there is no one-shot clip, trigger table or hold. `paint` / `paint_half`
advance the loop and request the 50 ms frames, and a mood change restarts the
new loop at the rest pose. Criterion 4 still applies: Reduce motion holds the
still. The trigger machinery (`Clip`, `trigger()`, `publish`) was removed. The
tests and verify steps below describe the superseded one-shot behaviour; the
current tests cover the loop.

**Update 2026-12-04: animation removed.** The mascot does not animate at all.
It shows the still pose of its current mood, exactly as the app drew it before
any animation existed. This supersedes the 2026-12-03 loop and drops M2 as a
whole. The API is `paint(painter, rect, mood, look, cache)` and
`paint_half(painter, window_rect, look, cache)`: there is no `Pose`, `pose_at`,
playback, trigger, key-pose table, 50 ms frame or `motion::MASCOT_CLIP`. The
mood still follows the timer state, and painting the mascot requests no
repaint. The four key poses stay under `assets/art/mascot/animations/` as
design material; the app does not embed or draw them.

**Tests:** trigger table from snapshot pairs; `pose_at` returns `REST` at 0 s and ≥ 2 s for every mood; reduce motion → always REST; repaint request interval while playing (check `ctx.repaint` requests via a counter in a test-only hook or by asserting the requested delay returned from a pure function).

**Verify:** start, pause, resume, let a 1-minute block end; each reaction plays once; turn on Reduce motion: nothing moves.
