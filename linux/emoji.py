#!/usr/bin/env python3
"""emoji.py OUT.ttf [IN.ttf] : makes "Verger Emoji" for the coloured emoji of the app from "Twemoji Mozilla", the font that Firefox brings with it
(drawings by Twitter and others, CC BY 4.0). Wine can draw it, because its emoji are coloured outlines; those of Noto Color Emoji are pictures.
The copy gets what the original lacks: a space, and no width for the marks that draw nothing. It stays on this computer and is not part of the fork.
Ends with 1 when no Firefox font is found."""
import glob, sys
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables._g_l_y_f import Glyph

PLACES = ["/snap/firefox/current/usr/lib/firefox", "/usr/lib/firefox", "/usr/lib64/firefox", "/usr/lib/firefox-esr", "/opt/firefox",
          "/usr/lib/thunderbird", "/usr/lib64/thunderbird", "/snap/thunderbird/current/usr/lib/thunderbird", "/snap/thunderbird/current",
          "/var/lib/flatpak/app/org.mozilla.firefox/current/active/files/lib/firefox", "/usr/share/fonts/truetype"]
source = sys.argv[2:] or [f for p in PLACES for f in glob.glob(p + "/fonts/TwemojiMozilla.ttf") + glob.glob(p + "/**/TwemojiMozilla.ttf")]
if not source: sys.exit("no TwemojiMozilla.ttf found (it comes with Firefox)")

font = TTFont(source[0])
if "COLR" not in font or font["COLR"].version != 0: sys.exit(f"{source[0]}: not the kind of colour font that Wine can draw")
em, order, cmap = font["head"].unitsPerEm, font.getGlyphOrder(), font.getBestCmap()
def empty(name, width):
    font["glyf"][name] = Glyph(); font["hmtx"][name] = (width, 0)
def put(char, name):
    for t in font["cmap"].tables:
        if t.isUnicode() and t.format != 14: t.cmap[char] = name
if 0x20 not in cmap:
    font.setGlyphOrder(order + ["vergerspace"]); empty("vergerspace", em // 4)
    for c in (0x20, 0xA0): put(c, "vergerspace")
for c in (0x200D, 0xFE0E, 0xFE0F, 0x20E3):
    if c in cmap: empty(cmap[c], 0)
for n in font["name"].names:
    if n.nameID in (1, 4, 16): n.string = "Verger Emoji"
    elif n.nameID == 6: n.string = "VergerEmoji"
font.save(sys.argv[1])
print(f"{sys.argv[1]}: {len(cmap)} signs from {source[0]}")
