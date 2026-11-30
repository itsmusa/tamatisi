"""Normalise the traced Tamatisi icons (design/traces) onto the 24 px grid (design/icons).

- strips C2PA metadata
- ink colour -> currentColor, red -> accent token
- fits each glyph to an optical size, centred on the 24 grid
- thickens thin traced outlines with a same-colour stroke so line weight matches
Usage: python3 design/tools/normalise_traces.py [TRACES_DIR] [OUT_DIR]
"""
import os, pathlib, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from svgtools import ink_bbox, weight as _weight

DESIGN = pathlib.Path(__file__).resolve().parent.parent
weight = lambda path, channel_color=None: _weight(path, channel_color)

INK, RED = '#2E3B43', '#CF492F'
ACCENT = '#C7462D'
TARGET_W = 1.6  # old-metric px at 24; equals the native weight of the close glyph (~2px true)

# name: (source file(s) for shared bbox, max dimension, dx, dy, thicken?)
SPECS = {
    'play':          (['icon-play.svg'], 14, 1.0, 0, False),
    'pause':         (['icon-pause.svg'], 14, 0, 0, False),
    'close':         (['icon-close-x.svg'], 12, 0, 0, True),
    'music':         (['icon-music.svg'], 16, 0, 0, True),
    'chart':         (['icon-chart.svg', 'icon-chart-active.svg'], 20, 0, 0, True),
    'chart-active':  (['icon-chart-active.svg', 'icon-chart.svg'], 20, 0, 0, True),
    'tomato':        (['tomato-outline.svg', 'tomato-filled.svg'], 20, 0, 0, True),
    'tomato-filled': (['tomato-filled.svg', 'tomato-outline.svg'], 20, 0, 0, False),
}


def groups(src):
    """Return list of (colour, inner-group-xml) from a source svg."""
    out = []
    for g in re.findall(r'<g id="[^"]*">.*?</g>', src, re.S):
        col = re.search(r'fill="(#[0-9A-Fa-f]{6})"', g).group(1).upper()
        out.append((col, g))
    return out


def union(bbs):
    return (min(b[0] for b in bbs), min(b[1] for b in bbs), max(b[2] for b in bbs), max(b[3] for b in bbs))


def fit(bb, size, dx=0, dy=0):
    w, h = bb[2] - bb[0], bb[3] - bb[1]
    s = size / max(w, h)
    tx = 12 + dx - (bb[0] + w / 2) * s
    ty = 12 + dy - (bb[1] + h / 2) * s
    return s, tx, ty


def restyle(g, col, s, thicken, wts):
    new_fill = 'currentColor' if col == INK else ACCENT
    cls = 'tm-ink' if col == INK else 'tm-accent'
    g = re.sub(r'\sid="[^"]*"', '', g)
    g = re.sub(r'fill="#[0-9A-Fa-f]{6}"', f'fill="{new_fill}"', g)
    g = re.sub(r'class="[^"]*"', f'class="{cls}"', g)
    if thicken:
        w = wts.get(col, 0) * s
        add = max(0.0, TARGET_W - w)
        if add > 0.05:
            g = g.replace('fill-rule="evenodd"',
                          f'fill-rule="evenodd" stroke="{new_fill}" stroke-width="{add / s:.2f}" stroke-linejoin="round"')
    return g


def emit(name, title, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none">\n'
            f'<title>{title}</title>\n{body}\n</svg>\n')


def main(src_dir, out_dir):
    os.makedirs(out_dir, exist_ok=True)
    p = lambda f: os.path.join(src_dir, f)
    report = []
    for name, (files, size, dx, dy, thick) in SPECS.items():
        src = open(p(files[0]), encoding='utf-8').read()
        bb = union([ink_bbox(p(f)) for f in files])
        s, tx, ty = fit(bb, size, dx, dy)
        wts = {INK: weight(p(files[0]), channel_color=(0x2E, 0x3B, 0x43)),
               RED: weight(p(files[0]), channel_color=(0xCF, 0x49, 0x2F))}
        parts = [restyle(g, c, s, thick, wts) for c, g in groups(src)]
        body = f'<g transform="translate({tx:.3f} {ty:.3f}) scale({s:.4f})">\n' + '\n'.join(parts) + '\n</g>'
        open(os.path.join(out_dir, f'{name}.svg'), 'w').write(emit(name, f'Tamatisi {name.replace("-", " ")}', body))
        report.append(f'{name:14} scale {s:.3f}')

    # music-muted: normalised music note + the original hand-drawn slash refitted across it
    music = open(p('icon-music.svg'), encoding='utf-8').read()
    mbb = ink_bbox(p('icon-music.svg'))
    ms, mtx, mty = fit(mbb, 16)
    mw = {INK: weight(p('icon-music.svg'), channel_color=(0x2E, 0x3B, 0x43))}
    note = restyle(groups(music)[0][1], INK, ms, True, mw)
    muted = open(p('icon-music-muted.svg'), encoding='utf-8').read()
    slash_col, slash = [(c, g) for c, g in groups(muted) if c == RED][0]
    sbb = re.findall(r'[-\d.]+,[-\d.]+', re.search(r'\sd="([^"]+)"', slash).group(1))
    xs = [float(v.split(',')[0]) for v in sbb]; ys = [float(v.split(',')[1]) for v in sbb]
    sbox = (min(xs), min(ys), max(xs), max(ys))
    ss, stx, sty = fit(sbox, 17)
    sw = {RED: weight(p('icon-music-muted.svg'), channel_color=(0xCF, 0x49, 0x2F))}
    slash = restyle(slash, RED, ss, True, sw)
    body = (f'<g transform="translate({mtx:.3f} {mty:.3f}) scale({ms:.4f})">\n{note}\n</g>\n'
            f'<g transform="translate({stx:.3f} {sty:.3f}) scale({ss:.4f})">\n{slash}\n</g>')
    open(os.path.join(out_dir, 'music-muted.svg'), 'w').write(emit('music-muted', 'Tamatisi music muted', body))
    report.append(f'{"music-muted":14} note {ms:.3f} slash {ss:.3f}')
    print('\n'.join(report))


if __name__ == '__main__':
    src = sys.argv[1] if len(sys.argv) > 1 else DESIGN / 'traces'
    out = sys.argv[2] if len(sys.argv) > 2 else DESIGN / 'icons'
    if not os.path.isdir(src):
        print(f"skipped: {src} not found (git-ignored, local only). The committed icons are kept.")
        sys.exit(0)
    main(str(src), str(out))
