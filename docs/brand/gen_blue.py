#!/usr/bin/env python3
"""Generate the blue versions of docs/brand/ and rebuild index.html (BRAND-ICONS-BLUE).

Usage: python3 -I docs/brand/gen_blue.py docs/brand

The shapes come from gen.py unchanged. gen.py runs into a temp dir (the original
files stay as they are), then every color of its SVG output goes through the
per-style map below. An unmapped color stops the script, so no original color
is left in a blue file.
"""
import os
import re
import sys
import tempfile

OUT = sys.argv[1]
HERE = os.path.dirname(os.path.abspath(__file__))

# Run gen.py into a temp dir and keep its functions.
g = {"__name__": "gen"}
_argv = sys.argv
sys.argv = ["gen.py", tempfile.mkdtemp(prefix="brand-orig-")]
with open(os.path.join(HERE, "gen.py"), encoding="utf-8") as f:
    exec(compile(f.read(), "gen.py", "exec"), g)
sys.argv = _argv

STYLES, icon_svg, banner_svg, write = g["STYLES"], g["icon_svg"], g["banner_svg"], g["write"]

# ---------------------------------------------------------------- blue maps
# Colors follow the Jetsion brand palette (issue #292, lead comment).
# Light-ground parts use the light theme values, dark-ground parts the dark ones.
JL = dict(primary="#075FD2", second="#007FBD", accent="#2CCAD8", bg="#E6F6FF", text="#112B43", line="#B8DFF4")
JD = dict(primary="#67AAFF", second="#53D8CE", accent="#67E8D8", bg="#091827", text="#EEF9FF", line="#29475B",
          ground="#071421", old="#0B6DFF")

# Dark icon tile: the light-theme text navy. It stays apart from the dark page ground (#071421)
# and from white, so the tile edge shows on both.
TILE = JL["text"]

# Per style: icon map (the icon keeps 1 look everywhere; dark-tile icons use JD,
# light-tile icons use JL), and the map for the rest of the dark and light banner.
BLUE = {
    "facet": dict(
        icon={"#0F4C5C": TILE, "#0B3D4A": JD["bg"], "#F2A541": JD["primary"],
              "#F7E8C9": JD["text"], "#5FB7AC": JD["second"]},
        dark={"#0B3440": JD["ground"], "#0F4C5C": JD["bg"], "#F7E8C9": JD["text"],
              "#F2A541": JD["primary"], "#5FB7AC": JD["second"]},
        light={"#F7E8C9": JL["bg"], "#0F4C5C": JL["text"], "#B86E1C": JL["primary"],
               "#E9D7B0": JL["line"], "#F2A541": JL["primary"], "#5FB7AC": JL["accent"]}),
    "orbit": dict(
        icon={"#12232F": TILE, "#7FE0C9": JD["primary"], "#F4F1E8": JD["text"]},
        dark={"#12232F": JD["ground"], "#F4F1E8": JD["text"], "#7FE0C9": JD["primary"]},
        light={"#F4F1E8": JL["bg"], "#12232F": JL["text"], "#1F6F63": JL["primary"]}),
    "sketch": dict(
        icon={"#FFF1D0": JL["bg"], "#2E2A24": JL["text"], "#E9B44C": JL["primary"],
              "#B9852A": JL["second"], "#5B8E55": JL["accent"]},
        dark={"#2E2A24": JD["ground"], "#FFF1D0": JD["text"], "#E9B44C": JD["primary"],
              "#5B8E55": JD["second"], "#F3E6C8": JD["text"]},
        light={"#FFF1D0": JL["bg"], "#2E2A24": JL["text"], "#5B8E55": JL["second"],
               "#E9B44C": JL["primary"]}),
    "retro": dict(
        icon={"#F6E7C8": JL["bg"], "#E8772E": JL["primary"], "#F2B134": JL["accent"],
              "#8A9A3B": JL["second"], "#3B2416": JL["text"]},
        dark={"#3B2416": JD["ground"], "#F6E7C8": JD["text"], "#E8772E": JD["primary"],
              "#F2B134": JD["second"], "#8A9A3B": JD["accent"]},
        light={"#F6E7C8": JL["bg"], "#3B2416": JL["text"], "#C2601F": JL["primary"],
               "#E8772E": JL["primary"], "#F2B134": JL["accent"], "#8A9A3B": JL["second"]}),
    "aurora": dict(
        icon={"#00B39A": JD["old"], "#9BE564": JD["second"], "#FFE66D": JD["text"],
              "#16403A": JD["line"], "#081A17": TILE},
        dark={"#081A17": JD["ground"], "#EFFFF6": JD["text"], "#9BE564": JD["second"],
              "#00B39A": JD["old"], "#FFE66D": JD["text"], "#16403A": JD["line"]},
        light={"#F1FBF3": JL["bg"], "#0C3B33": JL["text"], "#00866F": JL["second"],
               "#00B39A": JL["primary"], "#9BE564": JL["accent"], "#FFE66D": JL["line"],
               "#16403A": JD["line"], "#081A17": JD["ground"]}),
}
NOTE = {
    "facet": "深青底改海軍藍，琥珀改亮藍，第 3 段改青綠。",
    "orbit": "墨藍底改海軍藍，薄荷線改亮藍。仍是單色線條。",
    "sketch": "淡藍白紙、深藍墨水，三角形是亮藍加斜線，內圈青綠。",
    "retro": "日出改成海平線：3 環是亮藍、青綠、藍，底是淡藍白。",
    "aurora": "漸層改成亮藍、青綠、淡藍白，不含紫色。",
}

HEX = re.compile(r"#[0-9A-Fa-f]{6}\b")
ICON = re.compile(r'(<svg x="[^"]*" y="[^"]*" width="[^"]*" height="[^"]*" viewBox="0 0 512 512">)(.*?)(</svg>)', re.S)


def remap(svg, m, where):
    def sub(mo):
        c = mo.group(0).upper()
        if c not in m:
            raise SystemExit(f"{where}: no blue for {c}")
        return m[c]
    return HEX.sub(sub, svg)


def blue_icon(key, svg):
    return remap(svg, BLUE[key]["icon"], f"{key} icon")


def blue_banner(key, theme, svg):
    """Icon part with the icon map, the rest with the theme map."""
    mo = ICON.search(svg)
    pre, post = svg[:mo.start()], svg[mo.end():]
    m = BLUE[key][theme]
    return (remap(pre, m, f"{key} {theme}") + mo.group(1) + blue_icon(key, mo.group(2)) + mo.group(3)
            + remap(post, m, f"{key} {theme}"))


def used(key):
    cs = []
    for part in ("icon", "dark", "light"):
        for c in BLUE[key][part].values():
            if c not in cs:
                cs.append(c)
    return cs


# ---------------------------------------------------------------- files
for st in STYLES:
    k = st["key"]
    d = os.path.join(OUT, k, "blue")
    write(f"{d}/icon.svg", blue_icon(k, icon_svg(st, False)))
    write(f"{d}/icon-small.svg", blue_icon(k, icon_svg(st, True)))
    for (w, h) in [(1200, 630), (1920, 480)]:
        write(f"{d}/banner-{w}x{h}.svg", blue_banner(k, "dark", banner_svg(st, w, h, "dark")))
        write(f"{d}/banner-{w}x{h}-light.svg", blue_banner(k, "light", banner_svg(st, w, h, "light")))

# ---------------------------------------------------------------- html
VARIANTS = [("orig", "原版"), ("blue", "藍色版")]


def sym_id(k, v, small):
    return f"{k}-{v}-{'small' if small else 'full'}"


symbols = ""
for st in STYLES:
    k = st["key"]
    for small in (False, True):
        p = f"{k}{'s' if small else ''}-"
        svg = icon_svg(st, small, standalone=False)
        symbols += f'<symbol id="{sym_id(k, "orig", small)}" viewBox="0 0 512 512">{svg}</symbol>'
        pb = f"{k}B{'s' if small else ''}-"
        svgb = blue_icon(k, icon_svg(st, small, standalone=False, p=pb))
        symbols += f'<symbol id="{sym_id(k, "blue", small)}" viewBox="0 0 512 512">{svgb}</symbol>'


def use(k, v, size):
    return (f'<svg class="ic" width="{size}" height="{size}" viewBox="0 0 512 512" aria-hidden="true">'
            f'<use href="#{sym_id(k, v, size <= 32)}"/></svg>')


def swatches(k):
    chips = "".join(f'<span class="chip"><i style="background:{c}"></i>{c}</span>' for c in used(k))
    return f'<p class="hex"><b>依 Jetsion 品牌色</b>{chips}</p>'


# Proof sheet: every style at 16 and 32 px, original and blue, on 4 grounds.
GROUNDS = [("#FFFFFF", "白"), ("#E6F6FF", "淺藍白"), ("#071421", "深海軍藍"), ("#000000", "黑")]
proof_head = "".join(f'<th scope="col" style="--g:{c}">{n}<span>{c}</span></th>' for c, n in GROUNDS)
proof_rows = ""
for st in STYLES:
    k = st["key"]
    for v, vl in VARIANTS:
        cells = "".join(f'<td style="--g:{c}">{use(k, v, 16)}{use(k, v, 32)}</td>' for c, _ in GROUNDS)
        lab = st["name"]
        proof_rows += f'<tr class="{v}"><th scope="row"><span class="vt">{vl}</span>{lab}</th>{cells}</tr>'

SIZES = [16, 32, 48, 64, 128]
rows = ""
for st in STYLES:
    k = st["key"]
    cols = ""
    for v, vl in VARIANTS:
        base = k if v == "orig" else f"{k}/blue"
        icons = "".join(f'<figure>{use(k, v, s)}<figcaption>{s}</figcaption></figure>' for s in SIZES)
        banners = ""
        for (w, h) in [(1200, 630), (1920, 480)]:
            for theme in ("dark", "light"):
                label = "深色" if theme == "dark" else "淺色"
                fn = f"banner-{w}x{h}.svg" if theme == "dark" else f"banner-{w}x{h}-light.svg"
                svg = banner_svg(st, w, h, theme, p=f"h{k}{v}{w}{theme[0]}-", standalone=False)
                if v == "blue":
                    svg = blue_banner(k, theme, svg)
                banners += (f'<figure class="bn"><svg viewBox="0 0 {w} {h}" role="img" '
                            f'aria-label="omniplay {vl} banner {w}x{h} {label}">{svg}</svg>'
                            f'<figcaption>{w}×{h}・{label}・<a href="{base}/{fn}">{fn}</a></figcaption></figure>')
        if v == "orig":
            head = f'<p class="vdesc">{st["concept"]}</p>'
        else:
            head = swatches(k) + f'<p class="vdesc">{NOTE[k]}</p>'
        cols += f'''
    <div class="side {v}">
      <h3><span class="vt">{vl}</span>{st["name"]}</h3>
      {head}
      <div class="tile light">{icons}</div>
      <div class="tile dark">{icons}</div>
      <p class="files">檔案：<a href="{base}/icon.svg">icon.svg</a>・<a href="{base}/icon-small.svg">icon-small.svg</a></p>
      {banners}
    </div>'''
    rows += f'''
<section class="style" id="{k}">
  <h2>{st["name"]}</h2>
  <div class="pair">{cols}
  </div>
</section>'''

big = ""
for theme, label in (("light", "淺色底"), ("dark", "深色底")):
    for v, vl in VARIANTS:
        figs = "".join(f'<figure>{use(st["key"], v, 256)}<figcaption>{st["name"]}・{vl}</figcaption></figure>'
                       for st in STYLES)
        big += f'<h3>256 px・{label}・{vl}</h3><div class="tile {theme} big">{figs}</div>'

def pal_rows(t, label):
    names = dict(primary="主色", second="第 2 色", accent="強調色", bg="底色", text="文字", line="邊線",
                 ground="深色頁底", old="舊版主色")
    chips = "".join(f'<span class="chip"><i style="background:{c}"></i>{names[n]} {c}</span>' for n, c in t.items())
    return f'<p class="hex"><b>{label}</b>{chips}</p>'


palette = pal_rows(JL, "淺色主題") + pal_rows(JD, "深色主題")

nav = "".join(f'<a href="#{st["key"]}">{st["name"]}</a>' for st in STYLES)

html = f'''<!doctype html>
<html lang="zh-Hant-TW">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>omniplay 品牌設計稿</title>
<style>
:root {{ --bg:#F3FAFF; --fg:#112B43; --mute:#4C6278; --card:#FFFFFF; --line:#B8DFF4; --rule:#075FD2;
  --mono: ui-monospace, 'DejaVu Sans Mono', 'Noto Sans Mono', monospace; color-scheme: light; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg:#071421; --fg:#EEF9FF; --mute:#93ABC0; --card:#091827; --line:#29475B; --rule:#67AAFF; color-scheme: dark; }} }}
* {{ box-sizing: border-box; }}
body {{ margin:0; padding:28px 16px 56px; background:var(--bg); color:var(--fg); font:14px/1.6 system-ui, -apple-system, 'Segoe UI', 'Noto Sans', sans-serif; }}
.wrap {{ max-width:1480px; margin:0 auto; }}
h1 {{ font-size:28px; line-height:1.2; margin:0 0 6px; font-weight:800; letter-spacing:-0.01em; }}
.lead {{ color:var(--mute); margin:0 0 14px; max-width:72ch; }}
nav {{ display:flex; flex-wrap:wrap; gap:6px 16px; margin:0 0 28px; font-size:13px; }}
nav a {{ color:var(--fg); text-decoration:none; border-bottom:2px solid var(--rule); padding-bottom:1px; }}
a {{ color:inherit; }}
a:focus-visible {{ outline:2px solid var(--rule); outline-offset:2px; border-radius:2px; }}
h2 {{ font-size:20px; margin:0 0 12px; }}
h3 {{ font-size:15px; margin:0 0 6px; display:flex; align-items:baseline; gap:8px; }}
.vt {{ font:600 11px var(--mono); letter-spacing:.04em; padding:1px 6px; border-radius:4px; border:1px solid var(--line); color:var(--mute); }}
.blue .vt {{ border-color:var(--rule); color:var(--rule); }}

/* proof sheet */
.palette {{ background:var(--card); border:1px solid var(--line); border-radius:10px; padding:16px; margin:0 0 18px; }}
.palette .hex {{ margin:6px 0; }}
.proof {{ background:var(--card); border:1px solid var(--line); border-radius:10px; padding:16px; margin-bottom:32px; }}
.proof p {{ margin:0 0 10px; color:var(--mute); font-size:13px; max-width:72ch; }}
.scroll {{ overflow-x:auto; }}
.proof table {{ border-collapse:separate; border-spacing:0; min-width:560px; }}
.proof th, .proof td {{ padding:8px 12px; text-align:left; }}
.proof thead th {{ font-size:12px; font-weight:600; }}
.proof thead th span {{ display:block; font:11px var(--mono); color:var(--mute); }}
.proof tbody th {{ font-size:13px; font-weight:600; white-space:nowrap; }}
.proof tbody th .vt {{ margin-right:6px; }}
.proof td {{ background:var(--g); }}
.proof td .ic {{ display:inline-block; vertical-align:middle; margin-right:10px; }}
.proof tr.blue th, .proof tr.blue td {{ border-bottom:1px solid var(--line); }}
.proof tr.blue td {{ box-shadow: inset 0 -1px 0 rgba(0,0,0,.08); }}

/* style rows */
.style {{ margin:0 0 36px; padding-top:16px; border-top:3px solid var(--rule); }}
.pair {{ display:grid; grid-template-columns:repeat(2, minmax(0, 1fr)); gap:16px; align-items:start; }}
@media (max-width: 900px) {{ .pair {{ grid-template-columns:1fr; }} }}
.side {{ background:var(--card); border:1px solid var(--line); border-radius:10px; padding:14px; min-width:0; }}
.side.blue {{ border-color:var(--rule); }}
.vdesc {{ margin:4px 0 10px; color:var(--mute); font-size:13px; }}
.hex {{ display:flex; flex-wrap:wrap; align-items:center; gap:4px 12px; margin:4px 0 2px; font:12px var(--mono); }}
.hex b {{ font:600 12px system-ui, sans-serif; }}
.chip {{ display:inline-flex; align-items:center; gap:5px; white-space:nowrap; }}
.chip i {{ width:14px; height:14px; border-radius:3px; box-shadow: inset 0 0 0 1px rgba(127,127,127,.45); }}
.tile {{ display:flex; flex-wrap:wrap; align-items:flex-end; gap:12px; padding:12px; border-radius:8px; margin-bottom:6px; }}
.tile.light {{ background:#FFFFFF; border:1px solid #B8DFF4; color:#4C6278; }}
.tile.dark {{ background:#071421; color:#93ABC0; }}
.tile.big {{ gap:20px; }}
.tile.big figure {{ max-width:100%; }}
.tile.big .ic {{ max-width:100%; height:auto; }}
figure {{ margin:0; display:flex; flex-direction:column; align-items:center; gap:4px; }}
figcaption {{ font:11px var(--mono); }}
.ic {{ display:block; }}
.files {{ font-size:12px; color:var(--mute); margin:4px 0 10px; }}
.bn {{ align-items:stretch; margin-bottom:10px; }}
.bn svg {{ display:block; width:100%; height:auto; border-radius:6px; border:1px solid var(--line); }}
.bn figcaption {{ color:var(--mute); }}
.bigsec h3 {{ font-size:13px; color:var(--mute); margin:16px 0 6px; font-weight:600; }}
</style>
<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>{symbols}</defs></svg>
<div class="wrap">
<h1>omniplay 品牌設計稿</h1>
<p class="lead">5 種風格，每種有原版與藍色版。藍色版只換配色，造型不變。藍色版的配色依 Jetsion 品牌色（亮藍為主、青綠為輔）。字型只用系統字型。獨立的 SVG 檔在各風格的資料夾，藍色版在 <code>&lt;風格&gt;/blue/</code>。</p>
<div class="palette"><h2>藍色版的色碼：依 Jetsion 品牌色</h2>{palette}<p class="vdesc">淺色底的部分用淺色主題的值，深色底的部分用深色主題的值。深色底的 icon（Facet、Orbit、Aurora）用深色主題，底板用 #112B43，在深色頁面上也看得到邊緣。淺色底的 icon（Sketch、Sunrise）用淺色主題。</p></div>
<nav aria-label="風格">{nav}<a href="#big">256 px</a></nav>

<section class="proof" id="proof">
  <h2>小尺寸檢查</h2>
  <p>16 與 32 px 用簡化版 icon。每種風格的原版與藍色版放在 4 種底色上比較。</p>
  <div class="scroll"><table>
    <thead><tr><th scope="col">風格</th>{proof_head}</tr></thead>
    <tbody>{proof_rows}</tbody>
  </table></div>
</section>
{rows}
<section class="bigsec" id="big">
  <h2>App icon・256 px 實際大小</h2>
  {big}
</section>
</div>
'''
write(os.path.join(OUT, "index.html"), html)
print("ok")
