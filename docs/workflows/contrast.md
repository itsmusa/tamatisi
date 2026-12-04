# Contrast (WCAG AA)

How the app meets the contrast part of the accessibility pass (Q1, criterion 1),
and what it found.

The check lives in `src/ui/theme.rs` (`mod contrast`), next to the colour tokens it
tests. It holds three pure helpers and a table of pairs:

- relative luminance, from the sRGB linearisation and the 0.2126 / 0.7152 / 0.0722
  coefficients;
- the contrast ratio, `(lighter + 0.05) / (darker + 0.05)`;
- an alpha composite, so a translucent fill is resolved before it is compared.

The test enumerates the text/background and icon/background pairs the app draws
from the theme constants, composites any translucent fill over white and over Ink
(`#2E3B43`) as the worst cases, and asserts the WCAG AA ratio for each.

Thresholds:

- text: 4.5:1 normally, 3:1 when the text is large (at least 24 px, or 18.66 px
  bold);
- icons and chart bars: 3:1.

The table below is generated from the test output. Ratios are to two decimals and
are worst-case: a translucent fill was composited over white and over Ink before
the ratio was taken.

## Pairs

| Pair | Foreground | Background | Size | Threshold | Ratio | Pass |
|---|---|---|---|---|---|---|
| timer.digits | White on accent | Primary `#C7462D` | 32 px, bold | 3.0:1 | 4.84:1 | pass |
| timer.timeup | Ink | Window `#EDE8E6` | 24 px, bold | 3.0:1 | 9.48:1 | pass |
| task.input | Ink | Solid panel `#DFD9D4` | 13 px | 4.5:1 | 8.24:1 | pass |
| task.input.hint | Text 2 | Solid panel `#DFD9D4` | 11 px | 4.5:1 | 5.36:1 | pass |
| task.card.title | Ink | Paper `#FFFFFF` | 12 px | 4.5:1 | 11.52:1 | pass |
| task.card.done | Text 2 | Paper | 12 px | 4.5:1 | 7.49:1 | pass |
| task.card.meta | Text 2 | Paper | 11 px | 4.5:1 | 7.49:1 | pass |
| task.card.edit_hint | Text 3 | Paper | 11 px | 4.5:1 | 5.62:1 | pass |
| focus.line | Text 2 | Window `#EDE8E6` | 13 px | 4.5:1 | 6.17:1 | pass |
| stats.card.label | Text 2 | Solid panel | 14 px | 4.5:1 | 5.36:1 | pass |
| stats.card.number | Text accent | Solid panel | 32 px, bold | 3.0:1 | 5.23:1 | pass |
| stats.card.caption | Text 2 | Window | 12 px | 4.5:1 | 6.17:1 | pass |
| stats.summary | Ink | Window | 13 px | 4.5:1 | 9.48:1 | pass |
| stats.bar.today | Primary `#C7462D` | Solid panel | icon | 3.0:1 | 3.46:1 | pass |
| stats.bar.other | Text 3 | Solid panel | icon | 3.0:1 | 4.02:1 | pass |
| stats.bar.hover | Text 2 | Solid panel | icon | 3.0:1 | 5.36:1 | pass |
| stats.tick | Text 3 | Window | 11 px | 4.5:1 | 4.63:1 | pass |
| stats.tooltip | Ink | Paper | 12 px | 4.5:1 | 11.52:1 | pass |
| stats.tooltip.more | Text 3 | Paper | 11 px | 4.5:1 | 5.62:1 | pass |
| button.filled | White on accent | Primary `#C7462D` | 12 px | 4.5:1 | 4.84:1 | pass |
| button.outline | Text accent | Window | 12 px | 4.5:1 | 6.02:1 | pass |
| button.ghost | Text 2 | Window | 12 px | 4.5:1 | 6.17:1 | pass |
| round.filled | White on accent | Primary | icon | 3.0:1 | 4.84:1 | pass |
| round.outline | Ink | Window | icon | 3.0:1 | 9.48:1 | pass |
| round.ghost | Text 2 | Window | icon | 3.0:1 | 6.17:1 | pass |
| slider.knob | White | Primary | icon | 3.0:1 | 4.84:1 | pass |
| slider.fill | Primary | Paper | icon | 3.0:1 | 4.84:1 | pass |
| topbar.icon | Ink | Window | icon | 3.0:1 | 9.48:1 | pass |
| topbar.icon.pressed | Ink | Surface `#D3CCC5` | icon | 3.0:1 | 7.25:1 | pass |
| tabs.active | Text accent | Solid panel | 12 px | 4.5:1 | 5.23:1 | pass |
| tabs.inactive | Text 2 | Solid panel | 12 px | 4.5:1 | 5.36:1 | pass |
| tabs.separator | Text 2 | Solid panel | 12 px | 4.5:1 | 5.36:1 | pass |
| chip | Text 2 | Surface `#D3CCC5` | 12 px | 4.5:1 | 4.71:1 | pass |
| stepper.label | Ink | Paper | 14 px | 4.5:1 | 11.52:1 | pass |
| stepper.sign | Text 2 | Paper | icon | 3.0:1 | 7.49:1 | pass |
| pill.time | Ink | Pill frost | 24 px, bold | 3.0:1 | 7.84:1 | pass |
| pill.line | Text 2 | Pill frost | 11 px | 4.5:1 | 5.10:1 | pass |
| pill.break_ring | Primary soft | Pill frost | icon | 3.0:1 | 1.91:1 | fail |

## Failures

Two pairs fail today. The first is listed in the test's `KNOWN_FAILURES` table,
so the test stays green while the failure is visible. The second — the focus
ring — is **not** in the contrast test at all, so the test cannot catch it. Both
need a maintainer decision:

| Pair | Ratio | Threshold | Why it is a known failure |
|---|---|---|---|
| pill.break_ring | 1.91:1 | 3.0:1 | The break ring's progress arc is Primary soft (`ACCENT_SOFT`, tomato-300), which the design uses as decoration and never for text. Over the pill's paper fill it reaches 2.81:1, and composited over Ink — the worst case — 1.91:1, below the 3:1 an icon or chart bar needs. Fixing it means changing the colour, which needs a token and a `docs/decisions.md` row; that is the maintainer's call. |
| focus.ring | 2.32:1 on Window, 2.01:1 on Solid panel, 2.81:1 on Paper | 3.0:1 | The keyboard focus ring is `ACCENT_SOFT` (tomato-300). It is below the 3:1 non-text threshold on all three surfaces the app draws it on. The focus-ring pair is absent from the contrast test's table and `KNOWN_FAILURES`, so the test passes without measuring it. Fixing it means darkening the ring or changing its role, which needs a token and a `docs/decisions.md` row; that is the maintainer's call. Do not change the colour or the test to hide it. |

Disabled text (`Text disabled`) is exempt from the contrast rules.

## Re-running

```bash
cargo test theme::contrast -- --nocapture
```

The report test prints every pair with the ratio the helpers computed, to two
decimals, which is where the table in this file comes from. The check test
asserts the same numbers against the WCAG AA thresholds.
