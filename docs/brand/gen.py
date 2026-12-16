#!/usr/bin/env python3
"""Generate docs/brand/ for BRAND-ICONS. Usage: python3 -I docs/brand/gen.py docs/brand"""
import math
import os
import sys

OUT = sys.argv[1]
NS = 'xmlns="http://www.w3.org/2000/svg"'
SANS = "system-ui, -apple-system, 'Segoe UI', Roboto, 'Noto Sans', sans-serif"
SERIF = "Georgia, 'Noto Serif', 'DejaVu Serif', serif"
MONO = "ui-monospace, 'DejaVu Sans Mono', 'Noto Sans Mono', monospace"
C = 256  # icon center


def tri(cx, cy, s):
    """Play triangle pointing right, visually centered on (cx, cy)."""
    pts = [(cx - s * 0.42, cy - s * 0.5), (cx - s * 0.42, cy + s * 0.5), (cx + s * 0.58, cy)]
    return " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)


def arc_dash(r, n, gap):
    circ = 2 * math.pi * r
    seg = circ / n
    return circ, seg, f"{seg - gap:.2f} {circ - seg + gap:.2f}"


def text_rect(box, cw):
    """Estimated box of wordmark + tagline; cw = wordmark char width / font size (kept wide)."""
    tx, ty, fs, tag = box
    x1 = max(tx + 8 * cw * fs, tx + fs * 0.04 + len(tag) * 0.62 * fs * 0.26)
    return tx, ty - fs * 0.8, x1, ty + fs * 0.55 + fs * 0.26 * 0.3


def clear_radius(px, py, rect, gap):
    """Distance from (px, py) to rect, minus gap: a circle around (px, py) inside it stays off the text."""
    x0, y0, x1, y1 = rect
    dx = max(x0 - px, 0, px - x1)
    dy = max(y0 - py, 0, py - y1)
    return math.hypot(dx, dy) - gap


# ---------------------------------------------------------------- styles
# Each style: key, name, concept, palette, why-not-like, font,
# icon(p, small) -> inner svg in 512 box, deco(p, w, h, theme) -> svg,
# themes: dict(dark=..., light=...) with bg / fg / sub colors.

def facet_icon(p, small):
    if small:
        return (f'<rect width="512" height="512" rx="112" fill="#0F4C5C"/>'
                f'<circle cx="256" cy="256" r="150" fill="none" stroke="#F2A541" stroke-width="84"/>'
                f'<polygon points="{tri(266, 256, 150)}" fill="#F7E8C9" stroke="#F7E8C9" stroke-width="16" stroke-linejoin="round"/>')
    circ, seg, dash = arc_dash(150, 3, 26)
    arcs = ""
    for i, col in enumerate(["#F2A541", "#F7E8C9", "#5FB7AC"]):
        arcs += (f'<circle cx="256" cy="256" r="150" fill="none" stroke="{col}" stroke-width="66" '
                 f'stroke-dasharray="{dash}" stroke-dashoffset="{-i * seg + 13:.2f}" transform="rotate(-90 256 256)"/>')
    return (f'<clipPath id="{p}clip"><rect width="512" height="512" rx="112"/></clipPath>'
            f'<g clip-path="url(#{p}clip)"><rect width="512" height="512" fill="#0F4C5C"/>'
            f'<polygon points="0,512 512,96 512,512" fill="#0B3D4A"/></g>'
            f'{arcs}'
            f'<polygon points="{tri(266, 256, 128)}" fill="#F2A541" stroke="#F2A541" stroke-width="12" stroke-linejoin="round"/>')


def facet_deco(p, w, h, t, box=None):
    a = "#0F4C5C" if t == "dark" else "#E9D7B0"
    b = "#F2A541"
    c = "#5FB7AC"
    r = h * 0.9
    cx, cy = w, h
    sw = h * 0.08
    if w / h < 2.5:  # 1200x630: keep the arc off the wordmark
        r = min(r, (clear_radius(cx, cy, text_rect(box, 0.64), h * 0.03) - sw / 2) / 0.6)
    out = f'<polygon points="{w * 0.55:.0f},{h} {w},{h * 0.15:.0f} {w},{h}" fill="{a}"/>'
    circ, seg, dash = arc_dash(r * 0.6, 3, 40)
    for i, col in enumerate([b, c, a]):
        out += (f'<circle cx="{cx:.0f}" cy="{cy:.0f}" r="{r * 0.6:.0f}" fill="none" stroke="{col}" stroke-width="{sw:.0f}" '
                f'stroke-dasharray="{dash}" stroke-dashoffset="{-i * seg:.2f}" opacity="0.55"/>')
    for i, (x, y, s) in enumerate([(0.62, 0.18, 0.05), (0.7, 0.8, 0.035), (0.9, 0.12, 0.03)]):
        out += f'<polygon points="{tri(w * x, h * y, h * s * 2)}" fill="{[b, c, b][i]}" opacity="0.8"/>'
    return out


def orbit_icon(p, small):
    sw = 30 if not small else 56
    dot = 30 if not small else 52
    ang = math.radians(-45)
    r = 168 if not small else 150
    dx, dy = C + r * math.cos(ang), C + r * math.sin(ang)
    s = 150 if not small else 170
    out = (f'<rect width="512" height="512" rx="112" fill="#12232F"/>'
           f'<circle cx="256" cy="256" r="{r}" fill="none" stroke="#7FE0C9" stroke-width="{sw}"/>')
    if not small:
        out += f'<circle cx="256" cy="256" r="108" fill="none" stroke="#7FE0C9" stroke-width="10" opacity="0.45" stroke-dasharray="2 22" stroke-linecap="round"/>'
    out += (f'<polygon points="{tri(268, 256, s)}" fill="none" stroke="#F4F1E8" stroke-width="{sw}" stroke-linejoin="round"/>'
            f'<circle cx="{dx:.1f}" cy="{dy:.1f}" r="{dot + 14}" fill="#12232F"/>'
            f'<circle cx="{dx:.1f}" cy="{dy:.1f}" r="{dot}" fill="#F4F1E8"/>')
    return out


def orbit_deco(p, w, h, t, box=None):
    line = "#7FE0C9" if t == "dark" else "#1F6F63"
    cx, cy = w * 0.92, h * 0.5
    radii = [h * 0.3, h * 0.5, h * 0.7, h * 0.9]
    if w / h < 2.5:  # 1200x630: rings around the bottom-right corner, off the text
        cx, cy = w, h
        rmax = clear_radius(cx, cy, text_rect(box, 0.66), h * 0.03)
        radii = [rmax * f for f in (0.35, 0.57, 0.79, 1.0)]
    out = ""
    for i, r in enumerate(radii):
        out += f'<circle cx="{cx:.0f}" cy="{cy:.0f}" r="{r:.0f}" fill="none" stroke="{line}" stroke-width="2.5" opacity="{0.45 - i * 0.09:.2f}"/>'
        a = math.radians(200 + i * 37)
        out += f'<circle cx="{cx + r * math.cos(a):.0f}" cy="{cy + r * math.sin(a):.0f}" r="{6 + i * 2}" fill="{line}" opacity="0.8"/>'
    out += f'<line x1="0" y1="{h - 40}" x2="{w}" y2="{h - 40}" stroke="{line}" stroke-width="1.5" stroke-dasharray="2 10" opacity="0.5"/>'
    return out


def sketch_icon(p, small):
    if small:
        return ('<rect width="512" height="512" rx="120" fill="#FFF1D0"/>'
                '<circle cx="256" cy="256" r="160" fill="none" stroke="#2E2A24" stroke-width="64"/>'
                f'<polygon points="{tri(268, 256, 160)}" fill="#E9B44C" stroke="#2E2A24" stroke-width="28" stroke-linejoin="round"/>')
    return (f'<filter id="{p}rough" x="-5%" y="-5%" width="110%" height="110%">'
            f'<feTurbulence type="fractalNoise" baseFrequency="0.035" numOctaves="2" seed="7"/>'
            f'<feDisplacementMap in="SourceGraphic" scale="9"/></filter>'
            f'<pattern id="{p}hatch" width="18" height="18" patternUnits="userSpaceOnUse" patternTransform="rotate(35)">'
            f'<line x1="0" y1="0" x2="0" y2="18" stroke="#B9852A" stroke-width="5"/></pattern>'
            '<path d="M70 40 C180 22 340 26 440 44 C482 52 492 92 488 200 C484 330 494 420 470 462 '
            'C446 494 330 488 240 490 C140 492 60 496 38 462 C18 420 24 300 26 190 C28 96 26 50 70 40Z" fill="#FFF1D0"/>'
            f'<g filter="url(#{p}rough)" stroke-linecap="round" stroke-linejoin="round">'
            '<path d="M256 92 C352 88 424 160 420 256 C416 352 346 424 252 420 C158 416 90 348 92 254 '
            'C94 166 160 96 262 98" fill="none" stroke="#2E2A24" stroke-width="30"/>'
            '<path d="M244 112 C340 106 404 178 400 262 C396 350 330 404 246 400" fill="none" stroke="#5B8E55" stroke-width="14"/>'
            f'<polygon points="{tri(270, 258, 150)}" fill="#E9B44C"/>'
            f'<polygon points="{tri(270, 258, 150)}" fill="url(#{p}hatch)" opacity="0.7"/>'
            f'<polygon points="{tri(270, 258, 150)}" fill="none" stroke="#2E2A24" stroke-width="18"/>'
            '</g>')


def sketch_deco(p, w, h, t, box=None):
    ink = "#F3E6C8" if t == "dark" else "#2E2A24"
    out = f'<g filter="url(#{p}rough)" fill="none" stroke-linecap="round">'
    out += f'<path d="M{w * 0.55:.0f} {h * 0.82:.0f} C{w * 0.65:.0f} {h * 0.7:.0f} {w * 0.75:.0f} {h * 0.95:.0f} {w * 0.95:.0f} {h * 0.78:.0f}" stroke="#E9B44C" stroke-width="10"/>'
    out += f'<path d="M{w * 0.08:.0f} {h * 0.86:.0f} C{w * 0.2:.0f} {h * 0.82:.0f} {w * 0.3:.0f} {h * 0.9:.0f} {w * 0.42:.0f} {h * 0.84:.0f}" stroke="#5B8E55" stroke-width="8"/>'
    third = (0.9, 0.72, 0.04) if w / h < 2.5 else (0.74, 0.5, 0.04)  # 1200x630: off the wordmark
    for i, (x, y, r) in enumerate([(0.82, 0.22, 0.12), (0.93, 0.45, 0.06), third]):
        out += f'<circle cx="{w * x:.0f}" cy="{h * y:.0f}" r="{h * r:.0f}" stroke="{ink}" stroke-width="5" opacity="0.7"/>'
    out += '</g>'
    return out


def retro_rings(cx, cy, rs, sw, cols):
    return "".join(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="{c}" stroke-width="{sw}"/>'
                   for r, c in zip(rs, cols))


def retro_icon(p, small):
    if small:
        return ('<rect width="512" height="512" rx="96" fill="#F6E7C8"/>'
                + retro_rings(256, 256, [196, 120], 72, ["#E8772E", "#F2B134"])
                + f'<polygon points="{tri(268, 256, 120)}" fill="#3B2416" stroke="#3B2416" stroke-width="14" stroke-linejoin="round"/>')
    return (f'<clipPath id="{p}clip"><rect width="512" height="512" rx="96"/></clipPath>'
            f'<g clip-path="url(#{p}clip)"><rect width="512" height="512" fill="#F6E7C8"/>'
            '<rect y="392" width="512" height="40" fill="#E8772E"/><rect y="432" width="512" height="28" fill="#F2B134"/>'
            '<rect y="460" width="512" height="52" fill="#8A9A3B"/></g>'
            '<circle cx="256" cy="236" r="200" fill="#F6E7C8"/>'
            + retro_rings(256, 236, [176, 136, 96], 34, ["#E8772E", "#F2B134", "#8A9A3B"])
            + f'<polygon points="{tri(264, 236, 100)}" fill="#3B2416" stroke="#3B2416" stroke-width="12" stroke-linejoin="round"/>')


def retro_deco(p, w, h, t, box=None):
    cols = ["#E8772E", "#F2B134", "#8A9A3B"] if t == "dark" else ["#E8772E", "#F2B134", "#8A9A3B"]
    band = h * 0.06
    out = ""
    for i, c in enumerate(cols):
        y = h - band * (3 - i) - h * 0.04
        out += f'<rect x="0" y="{y:.0f}" width="{w}" height="{band:.0f}" fill="{c}"/>'
    # sun arcs at right
    cy = h - band * 3 - h * 0.04
    if w / h < 2.5:
        # 1200x630: keep the sun right of the tagline and below the wordmark.
        # Text widths are estimates on the wide side (serif, letter-spacing).
        tx, ty, fs, tagline = box
        gap = h * 0.03
        word_bottom = ty + fs * 0.3                      # descender of "y"
        tag_right = tx + fs * 0.04 + len(tagline) * 0.62 * fs * 0.26
        outer = min(cy - word_bottom - gap, (w - tag_right) / 2 - gap)
        r0 = outer / 1.065                               # outer edge = r0 + stroke / 2
        cx = tag_right + gap + outer
    else:
        cx, r0 = w - h * 0.42, h * 0.6
    for i, c in enumerate(cols):
        r = r0 * (1 - i * 0.24)
        out += f'<path d="M{cx - r:.0f} {cy:.0f} A{r:.0f} {r:.0f} 0 0 1 {cx + r:.0f} {cy:.0f}" fill="none" stroke="{c}" stroke-width="{r0 * 0.13:.0f}"/>'
    return out


def aurora_defs(p):
    return (f'<linearGradient id="{p}g" x1="0" y1="1" x2="1" y2="0">'
            '<stop offset="0" stop-color="#00B39A"/><stop offset="0.55" stop-color="#9BE564"/>'
            '<stop offset="1" stop-color="#FFE66D"/></linearGradient>'
            f'<radialGradient id="{p}bg" cx="0.3" cy="0.25" r="0.9">'
            '<stop offset="0" stop-color="#16403A"/><stop offset="1" stop-color="#081A17"/></radialGradient>')


def aurora_icon(p, small):
    out = aurora_defs(p)
    if small:
        return (out + f'<rect width="512" height="512" rx="128" fill="#081A17"/>'
                f'<circle cx="256" cy="256" r="150" fill="none" stroke="url(#{p}g)" stroke-width="88"/>'
                f'<polygon points="{tri(266, 256, 130)}" fill="#FFE66D" stroke="#FFE66D" stroke-width="16" stroke-linejoin="round"/>')
    return (out + f'<filter id="{p}glow" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="18"/></filter>'
            f'<rect width="512" height="512" rx="128" fill="url(#{p}bg)"/>'
            f'<circle cx="256" cy="256" r="148" fill="none" stroke="url(#{p}g)" stroke-width="70" filter="url(#{p}glow)" opacity="0.7"/>'
            f'<circle cx="256" cy="256" r="148" fill="none" stroke="url(#{p}g)" stroke-width="58"/>'
            f'<polygon points="{tri(266, 256, 118)}" fill="url(#{p}g)" stroke="url(#{p}g)" stroke-width="14" stroke-linejoin="round"/>')


def aurora_deco(p, w, h, t, box=None):
    op = "0.55" if t == "dark" else "0.35"
    out = f'<filter id="{p}blur" x="-20%" y="-50%" width="140%" height="200%"><feGaussianBlur stdDeviation="{h * 0.06:.0f}"/></filter>'
    out += f'<g filter="url(#{p}blur)" opacity="{op}">'
    out += (f'<path d="M{w * 0.45:.0f} {h * 0.9:.0f} C{w * 0.6:.0f} {h * 0.2:.0f} {w * 0.75:.0f} {h * 1.1:.0f} {w:.0f} {h * 0.15:.0f}" '
            f'fill="none" stroke="url(#{p}g)" stroke-width="{h * 0.16:.0f}" stroke-linecap="round"/>')
    out += (f'<path d="M{w * 0.6:.0f} {h * 0.05:.0f} C{w * 0.7:.0f} {h * 0.6:.0f} {w * 0.85:.0f} {h * 0.2:.0f} {w * 1.0:.0f} {h * 0.75:.0f}" '
            f'fill="none" stroke="#00B39A" stroke-width="{h * 0.1:.0f}" stroke-linecap="round"/>')
    out += '</g>'
    return out


STYLES = [
    dict(key="facet", name="Facet 切面", font=SANS, weight=800, spacing="-0.02em",
         concept="幾何：環切成 3 段，代表多個來源接成 1 個播放器。主色深青 #0F4C5C、琥珀 #F2A541、沙色 #F7E8C9。",
         why="主色是深青配琥珀，主圖形是分段圓環加三角形，沒有紅黑、沒有單一字母、沒有帶狀字形。",
         icon=facet_icon, deco=facet_deco,
         themes=dict(dark=dict(bg="#0B3440", fg="#F7E8C9", sub="#F2A541"),
                     light=dict(bg="#F7E8C9", fg="#0F4C5C", sub="#B86E1C"))),
    dict(key="orbit", name="Orbit 軌道", font=MONO, weight=600, spacing="0.02em",
         concept="線條：等粗單線的圓環與三角形，1 顆小圓點沿軌道移動。主色墨藍 #12232F、薄荷 #7FE0C9、米白 #F4F1E8。",
         why="只用單色線條與鏤空，不用漸層、不用實心色塊播放鈕，主色是墨藍配薄荷。",
         icon=orbit_icon, deco=orbit_deco,
         themes=dict(dark=dict(bg="#12232F", fg="#F4F1E8", sub="#7FE0C9"),
                     light=dict(bg="#F4F1E8", fg="#12232F", sub="#1F6F63"))),
    dict(key="sketch", name="Sketch 手繪", font=SANS, weight=700, spacing="0",
         concept="手繪感：抖動的筆觸、斜線陰影、不規則的底板。主色奶油 #FFF1D0、炭黑 #2E2A24、芥末黃 #E9B44C、葉綠 #5B8E55。",
         why="筆觸不規則、底色是奶油黃，三角形是芥末黃加斜線，和平整的品牌標誌形狀與配色都不同。",
         icon=sketch_icon, deco=sketch_deco,
         themes=dict(dark=dict(bg="#2E2A24", fg="#FFF1D0", sub="#E9B44C"),
                     light=dict(bg="#FFF1D0", fg="#2E2A24", sub="#5B8E55"))),
    dict(key="retro", name="Sunrise 復古", font=SERIF, weight=700, spacing="0.01em",
         concept="復古 70 年代：同心彩環與橫條紋，像日出。主色焦糖 #3B2416、橘 #E8772E、芥末 #F2B134、橄欖 #8A9A3B、米色 #F6E7C8。",
         why="用 3 色同心環與條紋，字型是襯線體，配色是大地色系，沒有紅色、黑色或藍紫。",
         icon=retro_icon, deco=retro_deco,
         themes=dict(dark=dict(bg="#3B2416", fg="#F6E7C8", sub="#F2B134"),
                     light=dict(bg="#F6E7C8", fg="#3B2416", sub="#C2601F"))),
    dict(key="aurora", name="Aurora 極光", font=SANS, weight=300, spacing="0.06em",
         concept="漸層：發光的圓環，青綠到黃綠到淡黃的漸層，像極光。主色深綠 #081A17、青綠 #00B39A、黃綠 #9BE564、淡黃 #FFE66D。",
         why="漸層是綠到黃，不是藍紫；主角是發光圓環，沒有城堡、弧線加號或「+」。",
         icon=aurora_icon, deco=aurora_deco,
         themes=dict(dark=dict(bg="#081A17", fg="#EFFFF6", sub="#9BE564"),
                     light=dict(bg="#F1FBF3", fg="#0C3B33", sub="#00866F"))),
]


def icon_svg(st, small, standalone=True, p=None):
    p = p or f"{st['key']}{'s' if small else ''}-"
    inner = st["icon"](p, small)
    head = f'<svg {NS} viewBox="0 0 512 512" width="512" height="512">' if standalone else ""
    return head + inner + ("</svg>" if standalone else "")


def banner_svg(st, w, h, theme, p=None, standalone=True):
    t = st["themes"][theme]
    p = p or f"{st['key']}-b{w}{theme[0]}-"
    isz = h * (0.42 if h > 500 else 0.5)
    ix = h * 0.18 if w < 1500 else w * 0.1
    iy = (h - isz) / 2
    fs = h * (0.19 if h > 500 else 0.2)
    tx = ix + isz + h * 0.09
    ty = h * 0.5 + fs * 0.12
    defs = ""
    if st["key"] == "sketch":
        defs += (f'<filter id="{p}rough" x="-5%" y="-5%" width="110%" height="110%">'
                 f'<feTurbulence type="fractalNoise" baseFrequency="0.02" numOctaves="2" seed="3"/>'
                 f'<feDisplacementMap in="SourceGraphic" scale="8"/></filter>')
    if st["key"] == "aurora":
        defs += aurora_defs(p)
    attrs = f'viewBox="0 0 {w} {h}"' + (f' width="{w}" height="{h}"' if standalone else "")
    head = f'<svg {NS} {attrs} role="img" aria-label="omniplay">' if standalone else ""
    tagline = "one player · every stream"
    fill_word = f'url(#{p}g)' if (st["key"] == "aurora" and theme == "dark") else t["fg"]
    body = (f'<defs>{defs}</defs><rect width="{w}" height="{h}" fill="{t["bg"]}"/>'
            + st["deco"](p, w, h, theme, box=(tx, ty, fs, tagline))
            + f'<svg x="{ix:.0f}" y="{iy:.0f}" width="{isz:.0f}" height="{isz:.0f}" viewBox="0 0 512 512">{st["icon"](p + "i-", False)}</svg>'
            + f'<text x="{tx:.0f}" y="{ty:.0f}" font-family="{SVG_ESC(st["font"])}" font-size="{fs:.0f}" font-weight="{st["weight"]}" '
              f'letter-spacing="{st["spacing"]}" fill="{fill_word}">omniplay</text>'
            + f'<text x="{tx + fs * 0.04:.0f}" y="{ty + fs * 0.55:.0f}" font-family="{SVG_ESC(st["font"])}" font-size="{fs * 0.26:.0f}" '
              f'font-weight="500" letter-spacing="0.08em" fill="{t["sub"]}">{tagline}</text>')
    return head + body + ("</svg>" if standalone else "")


def SVG_ESC(s):
    return s.replace("'", "&apos;")


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text + "\n")


# ---------------------------------------------------------------- files
for st in STYLES:
    d = os.path.join(OUT, st["key"])
    write(f"{d}/icon.svg", icon_svg(st, False))
    write(f"{d}/icon-small.svg", icon_svg(st, True))
    for (w, h) in [(1200, 630), (1920, 480)]:
        write(f"{d}/banner-{w}x{h}.svg", banner_svg(st, w, h, "dark"))
        write(f"{d}/banner-{w}x{h}-light.svg", banner_svg(st, w, h, "light"))

# ---------------------------------------------------------------- html
SIZES = [16, 32, 48, 64, 128, 256, 512]
symbols = ""
for st in STYLES:
    for small in (False, True):
        sid = f"{st['key']}-{'small' if small else 'full'}"
        symbols += f'<symbol id="{sid}" viewBox="0 0 512 512">{icon_svg(st, small, standalone=False)}</symbol>'


def use(st, size):
    small = size <= 32
    sid = f"{st['key']}-{'small' if small else 'full'}"
    return f'<svg class="ic" width="{size}" height="{size}" viewBox="0 0 512 512" aria-hidden="true"><use href="#{sid}"/></svg>'


cols = ""
for i, st in enumerate(STYLES, 1):
    k = st["key"]
    icons_light = "".join(f'<figure>{use(st, s)}<figcaption>{s}</figcaption></figure>' for s in SIZES[:5])
    icons_dark = icons_light
    banners = ""
    for (w, h) in [(1200, 630), (1920, 480)]:
        for theme in ("dark", "light"):
            label = "深色" if theme == "dark" else "淺色"
            fn = f"banner-{w}x{h}.svg" if theme == "dark" else f"banner-{w}x{h}-light.svg"
            banners += (f'<figure class="bn"><svg viewBox="0 0 {w} {h}" role="img" aria-label="omniplay banner {w}x{h} {label}">'
                        f'{banner_svg(st, w, h, theme, p=f"h{k}{w}{theme[0]}-", standalone=False)}</svg>'
                        f'<figcaption>{w}×{h}・{label}・<a href="{k}/{fn}">{fn}</a></figcaption></figure>')
    cols += f'''
<section class="col" id="{k}">
  <header><span class="num">{i:02d}</span><h2>{st["name"]}</h2></header>
  <p class="concept">{st["concept"]}</p>
  <p class="why"><b>和既有服務標誌的差異：</b>{st["why"]}</p>
  <h3>App icon・小尺寸（16、32 用簡化版）</h3>
  <div class="tile light">{icons_light}</div>
  <div class="tile dark">{icons_dark}</div>
  <p class="files">檔案：<a href="{k}/icon.svg">icon.svg</a>・<a href="{k}/icon-small.svg">icon-small.svg</a></p>
  <h3>Banner</h3>
  {banners}
</section>'''

bigsec = '<section class="bigsec"><h2>App icon・256 與 512 px 實際大小</h2>'
for size in (256, 512):
    for theme, label in (("light", "淺色底"), ("dark", "深色底")):
        figs = "".join(f'<figure>{use(st, size)}<figcaption>{st["name"]}・{size} px</figcaption></figure>' for st in STYLES)
        bigsec += f'<h3>{size} px・{label}</h3><div class="tile {theme} big">{figs}</div>'
bigsec += '</section>'

html = f'''<!doctype html>
<html lang="zh-Hant-TW">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>omniplay 品牌設計稿</title>
<style>
:root {{ --bg:#F5F4F0; --fg:#1E1E1C; --mute:#66645E; --card:#FFFFFF; --line:#DDDAD2; --tl:#FFFFFF; --td:#1A1A1A; color-scheme: light; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg:#141413; --fg:#ECEAE4; --mute:#A3A098; --card:#1D1D1B; --line:#33322E; color-scheme: dark; }} }}
* {{ box-sizing: border-box; }}
body {{ margin:0; padding:24px 16px 48px; background:var(--bg); color:var(--fg); font:14px/1.55 system-ui, sans-serif; }}
h1 {{ font-size:24px; margin:0 0 4px; }}
.lead {{ color:var(--mute); margin:0 0 20px; max-width:70ch; }}
.grid {{ display:grid; grid-template-columns:repeat(5, minmax(0, 1fr)); gap:16px; align-items:start; }}
@media (max-width: 1100px) {{ .grid {{ grid-template-columns:1fr; }} }}
.col {{ background:var(--card); border:1px solid var(--line); border-radius:10px; padding:14px; min-width:0; }}
.col header {{ display:flex; align-items:baseline; gap:8px; }}
.num {{ font:600 12px ui-monospace, monospace; color:var(--mute); }}
h2 {{ font-size:18px; margin:0; }}
h3 {{ font-size:12px; text-transform:uppercase; letter-spacing:.04em; color:var(--mute); margin:16px 0 6px; font-weight:600; }}
.concept {{ margin:6px 0; }}
.why {{ margin:6px 0; color:var(--mute); font-size:13px; }}
.tile {{ display:flex; flex-wrap:wrap; align-items:flex-end; gap:12px; padding:12px; border-radius:8px; margin-bottom:6px; }}
.tile.light {{ background:var(--tl); border:1px solid #E4E1D8; color:#555; }}
.tile.dark {{ background:var(--td); color:#AAA; }}
.tile.big {{ gap:20px; }}
.tile.big figure {{ max-width:100%; }}
.tile.big .ic {{ max-width:100%; height:auto; }}
.bigsec {{ margin-top:24px; }}
figure {{ margin:0; display:flex; flex-direction:column; align-items:center; gap:4px; }}
figcaption {{ font:11px ui-monospace, monospace; }}
.ic {{ display:block; }}
.bn {{ align-items:stretch; margin-bottom:10px; }}
.bn svg {{ display:block; width:100%; height:auto; border-radius:6px; border:1px solid var(--line); }}
.bn figcaption {{ color:var(--mute); }}
a {{ color:inherit; }}
.files {{ font-size:12px; color:var(--mute); }}
</style>
<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>{symbols}</defs></svg>
<h1>omniplay 品牌設計稿</h1>
<p class="lead">5 種風格並排比較。每種有 app icon（16 到 512 px，16 與 32 用簡化版）、1200×630 社群分享圖、1920×480 首頁橫幅，深色與淺色底各 1 次。字型只用系統字型。獨立的 SVG 檔在各風格的資料夾。</p>
<main class="grid">{cols}
</main>
{bigsec}
'''
write(os.path.join(OUT, "index.html"), html)
print("ok")
