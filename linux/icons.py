#!/usr/bin/env python3
"""icons.py <folder> : makes the icon font that Windows apps expect ("Segoe Fluent Icons", "Segoe MDL2 Assets") with own drawings of
the signs this app uses: search, back, more, folder, lock and so on. Without it those places stay empty. Nothing is taken from
Microsoft's fonts, only the numbers of the characters are the same."""
import math, pathlib, sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

EM, G = 2048, 128          # drawn on a grid of 16 x 16, y downwards
W = 1.1                    # width of a line

def capsule(a, b, w):
    (x, y), (u, v) = a, b; t = math.atan2(v - y, u - x); r = w / 2; n = 8
    return [(u + r * math.cos(t - math.pi / 2 + math.pi * i / n), v + r * math.sin(t - math.pi / 2 + math.pi * i / n)) for i in range(n + 1)] + \
           [(x + r * math.cos(t + math.pi / 2 + math.pi * i / n), y + r * math.sin(t + math.pi / 2 + math.pi * i / n)) for i in range(n + 1)]
def circle(x, y, r, n=40): return [(x + r * math.cos(2 * math.pi * i / n), y + r * math.sin(2 * math.pi * i / n)) for i in range(n)]
def line(*p, w=W, close=False): p = list(p) + ([p[0]] if close else []); return [capsule(a, b, w) for a, b in zip(p, p[1:])]
def ring(x, y, r, w=W): return [circle(x, y, r + w / 2), circle(x, y, r - w / 2)[::-1]]
def disc(x, y, r): return [circle(x, y, r)]
def arc(x, y, r, a, b, w=W, n=24):
    q = [(x + r * math.cos(math.radians(a + (b - a) * i / n)), y + r * math.sin(math.radians(a + (b - a) * i / n))) for i in range(n + 1)]
    return line(*q, w=w)
def solid(*p):
    p = list(p); s = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(p, p[1:] + p[:1]))
    return [p if s > 0 else p[::-1]]
def cut(*c): return [k[::-1] for k in c]      # a hole in what is filled below it
def box(x, y, u, v, w=W): return line((x, y), (u, y), (u, v), (x, v), w=w, close=True)
def star(r=6.6, k=.4): return [(8 + r * (1 if i % 2 == 0 else k) * math.sin(math.pi * i / 5), 8.5 - r * (1 if i % 2 == 0 else k) * math.cos(math.pi * i / 5)) for i in range(10)]

search = ring(6.7, 6.7, 4.6) + line((10.1, 10.1), (14.2, 14.2))
cross = line((3, 3), (13, 13)) + line((13, 3), (3, 13))
check = line((2.2, 8.6), (6, 12.4), (13.8, 4.4))
more = disc(3, 8, 1.05) + disc(8, 8, 1.05) + disc(13, 8, 1.05)
def chev(d, s=1.0):
    p = {'l': [(10.2, 3), (5.2, 8), (10.2, 13)], 'r': [(5.8, 3), (10.8, 8), (5.8, 13)], 'u': [(3, 10.2), (8, 5.2), (13, 10.2)], 'd': [(3, 5.8), (8, 10.8), (13, 5.8)]}[d]
    return line(*[(8 + (x - 8) * s, 8 + (y - 8) * s) for x, y in p])
def tri(d, s=1.0):
    p = {'l': [(10, 3.5), (5, 8), (10, 12.5)], 'r': [(6, 3.5), (11, 8), (6, 12.5)], 'u': [(3.5, 10), (8, 5), (12.5, 10)], 'd': [(3.5, 6), (8, 11), (12.5, 6)]}[d]
    return solid(*[(8 + (x - 8) * s, 8 + (y - 8) * s) for x, y in p])
back = line((14, 8), (2.2, 8)) + line((7.2, 3), (2.2, 8), (7.2, 13))
folder = line((1.8, 13), (1.8, 3.4), (6, 3.4), (7.8, 5.2), (14.2, 5.2), (14.2, 13), close=True)
person = ring(8, 5, 2.9) + arc(8, 14.6, 5.4, 180, 360) + line((2.6, 14.6), (13.4, 14.6))
padlock = box(3.2, 7, 12.8, 14) + disc(8, 10.5, .95)
lock = padlock + arc(8, 5, 2.9, 180, 360) + line((5.1, 5), (5.1, 7)) + line((10.9, 5), (10.9, 7))
unlock = padlock + arc(8, 4.4, 2.9, 180, 340) + line((5.1, 4.4), (5.1, 7))
play = solid((4, 2.2), (13.6, 8), (4, 13.8))
pause = solid((3.8, 2.6), (6.6, 2.6), (6.6, 13.4), (3.8, 13.4)) + solid((9.4, 2.6), (12.2, 2.6), (12.2, 13.4), (9.4, 13.4))
nexts = solid((2.6, 2.8), (11, 8), (2.6, 13.2)) + solid((11.6, 2.8), (13.2, 2.8), (13.2, 13.2), (11.6, 13.2))
prevs = solid((13.4, 2.8), (5, 8), (13.4, 13.2)) + solid((2.8, 2.8), (4.4, 2.8), (4.4, 13.2), (2.8, 13.2))
ff = solid((1.6, 3.4), (8, 8), (1.6, 12.6)) + solid((8, 3.4), (14.4, 8), (8, 12.6))
rew = solid((14.4, 3.4), (8, 8), (14.4, 12.6)) + solid((8, 3.4), (1.6, 8), (8, 12.6))
eject = solid((2.4, 9.4), (8, 3), (13.6, 9.4)) + solid((2.4, 11.4), (13.6, 11.4), (13.6, 13), (2.4, 13))
sort = line((4.8, 2.6), (4.8, 13.4)) + line((2, 5.4), (4.8, 2.6), (7.6, 5.4)) + line((11.2, 2.6), (11.2, 13.4)) + line((8.4, 10.6), (11.2, 13.4), (14, 10.6))
gear = ring(8, 8, 2) + ring(8, 8, 4.7) + sum((line((8 + 4.9 * math.cos(math.radians(a)), 8 + 4.9 * math.sin(math.radians(a))), (8 + 6.5 * math.cos(math.radians(a)), 8 + 6.5 * math.sin(math.radians(a))), w=1.9) for a in range(0, 360, 45)), [])
undo = line((6, 2.4), (2.6, 5.8), (6, 9.2)) + line((2.6, 5.8), (9.6, 5.8)) + arc(9.6, 9.6, 3.8, -90, 90) + line((9.6, 13.4), (5.4, 13.4))
mirror = lambda s: [[(16 - x, y) for x, y in c][::-1] for c in s]
info = disc(8, 4.9, .8) + line((8, 7.4), (8, 11.4))
bang = disc(8, 11.1, .8) + line((8, 4.6), (8, 8.6))
bars = line((2, 4), (14, 4)) + line((2, 8), (14, 8)) + line((2, 12), (14, 12))
speaker = line((1.8, 6), (4.6, 6), (8, 3), (8, 13), (4.6, 10), (1.8, 10), close=True)
trash = line((2.4, 4), (13.6, 4)) + line((6, 4), (6, 2.2), (10, 2.2), (10, 4)) + line((3.6, 4), (4.4, 14), (11.6, 14), (12.4, 4)) + line((6.8, 6.6), (6.8, 11.4)) + line((9.2, 6.6), (9.2, 11.4))
calendar = box(2, 3, 14, 14) + line((2, 6.4), (14, 6.4)) + line((5, 1.6), (5, 4)) + line((11, 1.6), (11, 4))
captions = box(1.8, 3, 14.2, 13) + line((4, 10.4), (7, 10.4)) + line((9, 10.4), (12, 10.4))
skip = lambda: arc(8, 8.6, 5.4, -60, 240) + line((8.2, .9), (5.3, 3.9), (8.8, 5.9))
globe = ring(8, 8, 6.2) + line((1.8, 8), (14.2, 8)) + arc(13.4, 8, 8.2, 131, 229) + arc(2.6, 8, 8.2, -49, 49)
people = ring(6, 5.2, 2.5) + arc(6, 14, 4.6, 180, 360) + line((1.4, 14), (10.6, 14)) + arc(10.6, 5.2, 2.5, -110, 110) + arc(10.4, 14, 4.4, -70, 0) + line((12.4, 14), (14.8, 14))
aspect = box(1.6, 3, 14.4, 13) + line((4, 7.4), (4, 5.4), (6.2, 5.4)) + line((12, 8.6), (12, 10.6), (9.8, 10.6))
move = folder + line((5, 9.2), (10.8, 9.2)) + line((8.6, 7), (10.8, 9.2), (8.6, 11.4))
letter = line((3, 13), (8, 2.6), (13, 13)) + line((4.8, 9.4), (11.2, 9.4))
question = arc(8, 5.8, 2.6, 180, 405) + line((9.84, 7.64), (8, 9.4), (8, 10)) + disc(8, 12.4, .8)
download = line((8, 2), (8, 11)) + line((4.2, 7.4), (8, 11.2), (11.8, 7.4)) + line((2.6, 14), (13.4, 14))
home = line((1.8, 8), (8, 2.2), (14.2, 8)) + line((3.4, 6.8), (3.4, 14), (12.6, 14), (12.6, 6.8))
copy = box(5, 1.8, 13.4, 11) + line((3, 4.6), (2.6, 4.6), (2.6, 14.2), (10.6, 14.2), (10.6, 13.4))
window = line((7, 3), (3, 3), (3, 13), (13, 13), (13, 9)) + line((9.4, 2.8), (13.2, 2.8), (13.2, 6.6)) + line((13.2, 2.8), (7.6, 8.4))
restore = box(2.6, 5, 11, 13.4) + line((5, 5), (5, 2.6), (13.4, 2.6), (13.4, 11), (11, 11))
plus, minus = line((8, 2), (8, 14)) + line((2, 8), (14, 8)), line((2, 8), (14, 8))
frame = ring(8, 8, 6.4)

SIGNS = [
    (search, 'E721 E11A E094 E71E F78B'), (cross, 'E711 E10A E894 E8BB E947 E106'), (check, 'E73E E001 E0E7 E8FB E10B F78C F78D'), (more, 'E712 E10C E0C2'),
    (chev('l'), 'E76B E0E2 E973 E00E E26C'), (chev('r'), 'E76C E0E3 E974 E00F E26B'), (chev('u'), 'E70E E0E4 E971 E010'), (chev('d'), 'E70D E0E5 E972 E011 E228'),
    (chev('l', .7), 'E96F'), (chev('r', .7), 'E970'), (chev('u', .7), 'E96D'), (chev('d', .7), 'E96E'),
    (tri('l'), 'EDD9'), (tri('r'), 'EDDA'), (tri('u'), 'EDDB'), (tri('d'), 'EDDC'),
    (back, 'E72B E112 E0A6 E0C4 E830'), (mirror(back), 'E72A E111 E0AD'), (folder, 'E8B7 E188 ED41'), (person, 'E77B E13D E2AF'), (people, 'E716 E125 E902'),
    (lock, 'E72E E1F6'), (unlock, 'E785 E1F7'), (move, 'E8DE E19C'), (sort, 'E8CB E174'), (undo, 'E7A7 E10E'), (mirror(undo), 'E7A6 E10D'),
    (plus, 'E710 E109 E948'), (minus, 'E738 E108 E949'), (gear, 'E713 E115'), (bars, 'E700 E8FD EA37 E14C'), (eject, 'F847'),
    (play, 'E768 F5B0 E102'), (pause, 'E769 F8AE E103'), (nexts, 'E893 E101 F8AD'), (prevs, 'E892 E100 F8AC'), (ff, 'EB9D'), (rew, 'EB9E'),
    (speaker + arc(8, 8, 3, -42, 42) + arc(8, 8, 5.6, -42, 42), 'E767 E15D E995'), (speaker + line((10.4, 6.2), (14, 9.8)) + line((14, 6.2), (10.4, 9.8)), 'E74F E198'),
    (skip(), 'ED3C'), (mirror(skip()), 'ED3D'), (captions, 'ED1E E7F0'), (captions, 'ED1F'), (globe, 'F2B7 E774 E12B'),
    (star() and line(*star(), close=True), 'E734 E1CE E0B8'), (solid(*star()), 'E735 E1CF E0B4'), (calendar, 'E787 E163'), (aspect, 'E799'), (letter, 'E8C1 E8D2'),
    (frame, 'F136 EA3A ECCA'), (frame + info, 'E946 E783'), (info, 'F13F'), (bang, 'F13C E8C9'), (line((5.4, 5.4), (10.6, 10.6)) + line((10.6, 5.4), (5.4, 10.6)), 'F13D'), (line((4.8, 8.2), (7, 10.4), (11.2, 5.8)), 'F13E'),
    (disc(8, 8, 6.9), 'EA3B F137'), (disc(8, 8, 3), 'E915 ECCC'), (line((4, 8), (12, 8), w=1.6), 'E73C'), (question, 'E9CE E897 E11B'),
    (trash, 'E74D E107'), (download, 'E896 E118'), (home, 'E80F E10F'), (copy, 'E8C8 E16F'), (window, 'E8A7 E2B4'), (box(2.4, 2.4, 13.6, 13.6), 'E922 E739 E003'), (restore, 'E923'), (minus, 'E921'),
]

def build(family, path):
    order, cmap, glyphs = ['.notdef', 'space'], {0x20: 'space'}, {'.notdef': TTGlyphPen(None).glyph(), 'space': TTGlyphPen(None).glyph()}
    for shape, codes in SIGNS:
        codes = [int(c, 16) for c in codes.split()]; pen = TTGlyphPen(None); name = 'uni%04X' % codes[0]
        for c in shape:
            q = [(round(x * G), round(EM - y * G)) for x, y in c]
            pen.moveTo(q[0]); [pen.lineTo(a) for a in q[1:]]; pen.closePath()
        order.append(name); glyphs[name] = pen.glyph()
        for c in codes:
            assert c not in cmap, hex(c)
            cmap[c] = name
    for g in glyphs.values():
        if g.numberOfContours > 0: g.flags[0] |= 0x40          # lines cross: the outlines overlap on purpose
    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(order); fb.setupCharacterMap(cmap); fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics({g: (EM, getattr(glyphs[g], 'xMin', 0) or 0) for g in order}); fb.setupHorizontalHeader(ascent=EM, descent=0)
    fb.setupNameTable({'familyName': family, 'styleName': 'Regular', 'uniqueFontIdentifier': family + ' (own drawings, Verger)', 'fullName': family,
                       'psName': family.replace(' ', ''), 'version': 'Version 1.0', 'copyright': 'Drawn for verger-patched. Not a Microsoft font.'})
    fb.setupOS2(sTypoAscender=EM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=EM, usWinDescent=0, usWeightClass=400, fsSelection=0x40)
    fb.setupPost(); fb.save(path); return cmap

if __name__ == '__main__':
    out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
    for family, name in (('Segoe Fluent Icons', 'verger-fluent.ttf'), ('Segoe MDL2 Assets', 'verger-mdl2.ttf')):
        print(out / name, len(build(family, out / name)), 'characters')
