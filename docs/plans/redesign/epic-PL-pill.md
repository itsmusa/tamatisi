# Epic PL: Pill mode (milestone M-B)

The pill replaces today's dark pill drawing. Behaviour that stays: drag,
hover-revealed controls with a 100 ms hold, two-step stop, one-click skip,
phase-end flash, full-screen hide, saved position.

---

## PL1 · Pill body and layout · M

**Depends on:** W2, F6.

**Story:** As a user with Tamatisi shrunk, I want a small glass pill with the
time, so that I can glance at it while I work.

**Read first:** FigCraft Pill page; `src/ui/mod.rs` (today's pill: widths, hover hold, track glide).

**Acceptance criteria**
1. `src/ui/pill.rs` draws the pill at (24, 24) inside the pill window: height `size::PILL_H` (56), `glass::pill` body, contents in a row with padding 8 left / 14 right and gap 10: ring (`size::PILL_RING` 40, F6 `ring`), a text column (time in `type_::HEADLINE` via `widgets::countdown`, optional state line in `type_::MICRO` `TEXT_2`), and the controls row (gap 4, 32 px round buttons).
2. Width hugs the contents and glides to the new width over `motion::WIDTH` with ease-out, like today's 172/236/210 widths.
3. Ring progress = `1 − remaining / total` (0 when Ready), glided over `motion::WIDTH` like today's track.
4. No task name ever appears on the pill.
5. `fn pill_layout(state: PillState, digit_widths) -> PillLayout` is pure and returns the body rect, ring rect, text rects and one rect per button; `fn widest_pill()` feeds W2's window size.

**Tests:** widths for each PL2 state are stable across two calls; progress clamps to 0..1; `widest_pill()` ≥ every state's width.

**Verify:** compare the Focus pill with the Pill page.

---

## PL2 · Pill states · M

**Depends on:** PL1.

**Story:** As a user, I want the pill to tell me the state at a glance.

**Acceptance criteria**
1. `enum PillState` with the 10 states below, chosen by `fn pill_state(snapshot, hovered, armed) -> PillState`:

   | State | When | Ring colour | Glyph | Big text | Small line | Buttons (left → right) |
   |---|---|---|---|---|---|---|
   | Ready | Focus · Ready | track only | `TomatoFilled` | `25:00` (focus length) | `Ready to focus` | Play (Filled), Expand (Ghost) |
   | Focus | Focus · Running, not hovered | `ACCENT` | `TomatoFilled` | time | — | — |
   | FocusHover | Focus · Running, hovered | `ACCENT` | `TomatoFilled` | time | — | Pause (Filled), Stop (Outline), Expand |
   | Stop | Focus · Running or Paused, stop armed | `ACCENT` | `TomatoFilled` | time | `Click again to stop` (`TEXT_ACCENT`) | Pause or Play (Filled), Stop (Armed), Expand |
   | Paused | Focus · Paused | `TEXT_DISABLED` | `TomatoFilled` | time (`TEXT_3`) | `Paused` | Play (Filled), Expand |
   | AlmostDone | Focus · Running, warn, not hovered | `ACCENT` | `TomatoFilled` | time (`TEXT_ACCENT`) | `Almost done` | — (hovered → FocusHover's buttons, keeps the red time) |
   | TimeUp | Break · Ready | full `ACCENT` | `TomatoFilled` | `Time up!` | `{focus_min} min of focus` | Start break (text button), Skip (Outline), Expand |
   | Break | Break · Running, not hovered | `ACCENT_SOFT` | `Tomato` | time | `Short break` | — |
   | BreakHover | Break · Running, hovered | `ACCENT_SOFT` | `Tomato` | time | `Short break` | Pause (Filled), Skip (Outline), Expand |
   | BreakPaused | Break · Paused | `TEXT_DISABLED` | `Tomato` | time (`TEXT_3`) | `Break paused` | Play (Filled), Expand |

2. Controls appear when the pointer enters and stay `motion::HOVER_HOLD` (100 ms) after it leaves; they fade and slide 4 px over `motion::CONTROLS` (Ready, Paused, TimeUp, BreakPaused and Stop show their buttons without hover).
3. Actions: Play → Start (Ready, TimeUp) or Resume (paused states); Pause → Pause; Stop → two-step (T3 rules); Skip → Skip (one click); Start break → Start; Expand → `Action::Expand`.
4. The phase-end flash glows around the pill (as today) for `motion::FLASH`.

**Tests:** `pill_state` table covering every row; button actions per state; hover hold keeps controls for 100 ms (UI harness with time steps).

**Verify:** compare each state with the Pill page; with a 1-minute focus, watch Focus → AlmostDone → TimeUp → Break.

---

## PL3 · Pill interaction and right-click menu · S

**Depends on:** PL2, W3.

**Story:** As a user, I want to move the pill, use its controls and open the
window or quit from it.

**Acceptance criteria**
1. Press-and-drag anywhere on the pill body outside buttons emits `Action::Drag` (existing path).
2. Double-click on the body (two clicks within `motion::DOUBLE_CLICK`, no drag between) emits `Action::Expand`.
3. Right-click opens a menu (P5), a solid Paper popover (F6) below the pill with three items: **Expand** (`Action::Expand`), **Settings…** (`Action::Expand` then `Action::Go(Screen::Settings)`), **Quit** (`Action::Quit`). Esc or a click elsewhere closes it. The pill window grows downward while the menu is open (the input shape includes the menu) and shrinks back after.
4. The input shape is the pill body (plus the menu while open).
5. README → Controls table: right-click opens the menu (Quit is in it); Troubleshooting "The timer will not quit" updated.

**Tests:** port `right_click_quits` to "right-click opens the menu; Quit item emits Quit"; drag emits Drag; double-click emits Expand; a click then a drag is not a double-click.

**Verify:** on GNOME: drag, double-click, right-click → each item.
