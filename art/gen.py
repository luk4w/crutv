from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
PAL = {
    ' ': (0, 0, 0),
    '#': (246, 229, 206),
    'r': (214, 40, 38),
    'd': (150, 22, 24),
    'f': (250, 210, 185),
    'o': (90, 30, 28),     # contorno do bife no ícone
}
ICON_BG = '#FFFFFF'  # fundo do ícone adaptável (vai para res/values/colors.xml)

STEAK = [
    '            ffffff    ',
    '          ffffrdddff  ',
    '        ffrrrrrrrddff ',
    '    ffffffrrrrrrrrdff ',
    '  fffrrrrrrrrrrrrdff  ',
    ' ffrrrrrrrrrrrrrrffdd ',
    'ffrrrrrrrrrrrffrffddd ',
    'ffrrrrrrrrrfffffrdddd ',
    'rffrrrrrrrffrrrrrdd   ',
    'rrfffrrrfffrdrrrdd    ',
    'rrrffffffffrdrrd      ',
    'rrrfffffffrrdd        ',
    'rrrrfffffrrrd         ',
    ' rrrrfffrrrd          ',
    '  rrrrrrrrd           ',
    '    rrrrrd            ',
    '      rrd             ',
]

# Letras com 9 pixels de altura (minúsculas com 7), traço de 2 pixels
FONT = {
    'C': ['  #### ',
          ' ######',
          '###  ##',
          '##     ',
          '##     ',
          '##     ',
          '###  ##',
          ' ######',
          '  #### '],
    'r': ['     ',
          '     ',
          '## ##',
          '#####',
          '##   ',
          '##   ',
          '##   ',
          '##   ',
          '##   '],
    'u': ['      ',
          '      ',
          '##  ##',
          '##  ##',
          '##  ##',
          '##  ##',
          '##  ##',
          '######',
          ' #### '],
    'T': ['rrrrrrrr',
          'rrrrrrrr',
          '   rr   ',
          '   rr   ',
          '   rr   ',
          '   rr   ',
          '   rr   ',
          '   rr   ',
          '   rr   '],
    'V': ['rr    rr',
          'rr    rr',
          'rr    rr',
          'rr    rr',
          ' rr  rr ',
          ' rr  rr ',
          '  rrrr  ',
          '  rrrr  ',
          '   rr   '],
}


def grid(art):
    w = max(map(len, art))
    return np.array([list(line.ljust(w)) for line in art])


def paste(dst, src, x, y):
    mask = src != ' '
    dst[y:y + src.shape[0], x:x + src.shape[1]][mask] = src[mask]


def render(g, scale, alpha=False):
    """alpha=True: o fundo (' ') sai transparente."""
    rgb = np.array([[PAL[c] for c in row] for row in g], dtype=np.uint8)
    img = Image.fromarray(rgb)
    if alpha:
        img.putalpha(Image.fromarray(np.where(g == ' ', 0, 255).astype(np.uint8)))
    return img.resize((g.shape[1] * scale, g.shape[0] * scale), Image.NEAREST)


def outline(g, c):
    """Contorno de 1 pixel (nas 4 direções) em volta do desenho."""
    o = np.full((g.shape[0] + 2, g.shape[1] + 2), ' ')
    o[1:-1, 1:-1] = g
    m = o != ' '
    near = np.zeros_like(m)
    near[1:] |= m[:-1]; near[:-1] |= m[1:]; near[:, 1:] |= m[:, :-1]; near[:, :-1] |= m[:, 1:]
    o[near & ~m] = c
    return o


def place(img, size):
    out = Image.new('RGB', size, PAL[' '])
    out.paste(img, ((size[0] - img.width) // 2, (size[1] - img.height) // 2))
    return out


steak = grid(STEAK)
ys, xs = np.nonzero(steak != ' ')

# ---- ícone adaptável: bife contornado + cor de fundo ---------------
lined = outline(steak, 'o')
lys, lxs = np.nonzero(lined != ' ')


def foreground(size, s, bg=None):
    """Bife contornado com pixels de s px, centrado numa imagem size x size."""
    out = Image.new('RGBA', (size, size), bg or (0, 0, 0, 0))
    img = render(lined, s, alpha=True)
    out.alpha_composite(img, (round(size / 2 - (lxs.mean() + 0.5) * s), round(size / 2 - (lys.mean() + 0.5) * s)))
    return out

# ---- banner: bife + "CruTV" sublinhado ------------------------------------
letters = [grid(FONT[c]) for c in 'CruTV']
text = np.full((11, sum(l.shape[1] for l in letters) + len(letters) - 1), ' ')
x = 0
for l in letters: # 1 pixel entre letras
    paste(text, l, x, 0)
    x += l.shape[1] + 1
text[10, :] = '#' # sublinhado, 1 pixel abaixo da base

GAP = 3
sy = round(4 - ys.mean()) # meio do bife na altura do meio das letras
top = min(0, sy)
logo = np.full((max(steak.shape[0] + sy, text.shape[0]) - top, steak.shape[1] + GAP + text.shape[1]), ' ')
paste(logo, steak, 0, sy - top)
paste(logo, text, steak.shape[1] + GAP, -top)

# ---- saída ----------------------------------------------------------------
res = ROOT / 'res'
(res / 'drawable-xhdpi').mkdir(parents=True, exist_ok=True)
place(render(logo, 4), (320, 180)).save(res / 'drawable-xhdpi' / 'banner.png')
for d, size, s in [('mdpi', 108, 2), ('hdpi', 162, 4), ('xhdpi', 216, 5), ('xxhdpi', 324, 7), ('xxxhdpi', 432, 10)]:
    (res / f'mipmap-{d}').mkdir(exist_ok=True)
    foreground(size, s).save(res / f'mipmap-{d}' / 'ic_launcher_foreground.png')
(res / 'mipmap-anydpi-v26').mkdir(exist_ok=True)
(res / 'mipmap-anydpi-v26' / 'ic_launcher.xml').write_text('''\
<?xml version="1.0" encoding="utf-8"?>
<!-- Gerado por art/gen.py -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/icon_bg" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
</adaptive-icon>
''', encoding='utf-8')
(res / 'values' / 'colors.xml').write_text(f'''\
<?xml version="1.0" encoding="utf-8"?>
<!-- Gerado por art/gen.py: mude ICON_BG lá -->
<resources>
    <color name="icon_bg">{ICON_BG}</color>
</resources>
''', encoding='utf-8')
out = ROOT / 'art'
# Ficha do Play (não vai no APK). Ícone quadrado: o Play recorta sozinho
foreground(512, 18, ICON_BG).convert('RGB').save(out / 'play-icon-512.png')  # 512px = 72dp
place(render(logo, 16), (1280, 720)).save(out / 'play-banner-1280x720.png')
print('ok: logo', logo.shape, 'ícone', lined.shape)
