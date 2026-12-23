"""Draws the logo: assets/icon.ico for the exe, assets/logo.png, and raw pixels for the game window."""
import io, math, os, struct
from PIL import Image, ImageDraw, ImageFilter
out = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'assets')

def draw(size):
    k = 8 if size <= 64 else 4
    n = size * k
    small, tiny = size <= 48, size <= 24          # small icons get fewer, bolder shapes
    p = lambda x, y: (x * n, y * n)
    im = Image.new('RGBA', (n, n)); d = ImageDraw.Draw(im)
    top, low = (61, 67, 133), (255, 178, 134)
    for y in range(n):
        t = min(1, y / n / .82); d.line([(0, y), (n, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip(top, low)) + (255,))
    if not tiny:
        d.ellipse([p(.62, .50), p(.88, .76)], fill=(255, 243, 210))
        d.polygon([p(0, .80), p(.20, .60), p(.36, .74), p(.60, .56), p(.80, .72), p(1, .62), p(1, 1), p(0, 1)], fill=(141, 103, 150))
    d.polygon([p(0, .86), p(.26, .74), p(.5, .84), p(.78, .73), p(1, .84), p(1, 1), p(0, 1)], fill=(47, 42, 77))
    # Parachute
    cx, rim, r, h = .5, (.47 if tiny else .44), (.43 if tiny else .39), (.40 if tiny else .34)
    gores = 3 if tiny else 5
    man = .60 if tiny else .62
    w = max(1, int(n * (.045 if tiny else .03 if small else .012)))
    for i in range(gores + 1):
        u = i / gores * 2 - 1
        if tiny and abs(u) < .9: continue
        d.line([p(cx + u * r, rim), p(cx + (.05 if u > 0 else -.05), man + .03)], fill=(28, 32, 48), width=w)
    pt = lambda u, a: p(cx + u * r * math.cos(a), rim - h * math.sin(a))
    steps = [i / 40 * math.pi / 2 for i in range(41)]
    for g in range(gores):
        u0, u1 = g / gores * 2 - 1, (g + 1) / gores * 2 - 1
        red = g % 2 == 0
        shade = 1 - max(0, g / (gores - 1) - .4) * .35
        c = tuple(int(v * shade) for v in ((230, 57, 70) if red else (255, 250, 240)))
        d.polygon([pt(u0, a) for a in steps] + [pt(u1, a) for a in reversed(steps)], fill=c)
        d.ellipse([p(cx + u0 * r, rim - .028), p(cx + u1 * r, rim + .028)], fill=tuple(int(v * .82) for v in c))
    # Parachutist
    s = 1.5 if tiny else 1.2 if small else 1.0
    b = lambda x0, y0, x1, y1, c, rad=.012: d.rounded_rectangle([p(cx + x0 * s, man + y0 * s), p(cx + x1 * s, man + y1 * s)], rad * n, fill=c)
    if not tiny:
        for q in (-1, 1): d.line([p(cx + q * .03 * s, man + .085 * s), p(cx + q * .062 * s, man - .005)], fill=(76, 99, 64), width=int(n * .026 * s))
    b(-.040, .150, -.006, .245, (49, 67, 43)); b(.006, .150, .040, .245, (49, 67, 43))
    b(-.045, .065, .045, .170, (92, 118, 76))
    if not tiny: b(-.045, .092, .045, .110, (255, 209, 102), 0)
    b(-.030, .010, .030, .070, (231, 185, 140), .025)
    d.pieslice([p(cx - .042 * s, man - .012 * s), p(cx + .042 * s, man + .075 * s)], 180, 360, fill=(230, 57, 70))
    mask = Image.new('L', (n, n)); ImageDraw.Draw(mask).rounded_rectangle([0, 0, n - 1, n - 1], n * .2, fill=255)
    im.putalpha(mask)
    im = im.resize((size, size), Image.LANCZOS)
    return im.filter(ImageFilter.UnsharpMask(.6, 60, 0)) if tiny else im

os.makedirs(out, exist_ok=True)
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
pics = {s: draw(s) for s in sizes}
blobs = []
for s in sizes:
    f = io.BytesIO(); pics[s].save(f, 'PNG', optimize=True); blobs.append(f.getvalue())
at = 6 + 16 * len(sizes); head = struct.pack('<HHH', 0, 1, len(sizes))
for s, b in zip(sizes, blobs): head += struct.pack('<BBBBHHII', s % 256, s % 256, 0, 0, 1, 32, len(b), at); at += len(b)
open(os.path.join(out, 'icon.ico'), 'wb').write(head + b''.join(blobs))
for s in (16, 32, 64): open(os.path.join(out, f'icon{s}.rgba'), 'wb').write(pics[s].tobytes())
draw(512).save(os.path.join(out, 'logo.png'), optimize=True)
