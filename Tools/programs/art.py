#!/usr/bin/env python3
"""Draws the pictures for the programs that come with MacPCE, as rows of pixels for its assembler.

    Tools/programs/art.py      writes resources/programs/lib/{hello,lake,firefly}.inc
"""
import math, os, re
LIB = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../resources/programs/lib/')
HEX = '.123456789ABCDEF'

def rows(kind, w, h, dot):
    return ''.join(f'        .{kind} "' + ''.join(HEX[dot(x, y)] for x in range(w)) + '"\n' for y in range(h))
def part(name, kind, w, h, dot, note=''):
    return f'{name}:{" " if note else ""}{"; " + note if note else ""}\n' + rows(kind, w, h, dot)
def rgb(name, *colours):
    return f'{name}: .rgb ' + ', '.join('$' + c for c in colours) + '\n'
BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
def shade(v, n, x, y):
    """0 to 1 as one of n shades, with dots where it's in between."""
    v = max(0, min(.9999, v)) * (n - 1)
    return min(n - 1, int(v) + (v % 1 > (BAYER[y % 4][x % 4] + .5) / 16))
def write(name, says, text):
    open(LIB + name, 'w').write(f'; {says} Drawn by Tools/programs/art.py.\n' + text)

# The letters there are already
font = {}
source = open(LIB + 'font.inc').read().split('\n')[2:]
for i in range(59):
    font[chr(32 + i)] = [re.search('"(.*)"', l).group(1) for l in source[i * 9 + 1:i * 9 + 9]]

# MARK: Hello

def twice(g):
    """Twice as big, with its corners cut rather than stepped."""
    n = len(g)
    at = lambda x, y: g[y][x] if 0 <= x < n and 0 <= y < n else 0
    out = [[0] * n * 2 for _ in range(n * 2)]
    for y in range(n):
        for x in range(n):
            a, b, c, d, p = at(x, y - 1), at(x + 1, y), at(x - 1, y), at(x, y + 1), at(x, y)
            out[y * 2][x * 2] = a if c == a and c != d and a != b else p
            out[y * 2][x * 2 + 1] = b if a == b and a != c and b != d else p
            out[y * 2 + 1][x * 2] = c if d == c and d != b and c != a else p
            out[y * 2 + 1][x * 2 + 1] = d if b == d and b != a and d != c else p
    return out
def letter(c):
    big = twice(twice([[int(p == '1') for p in l] for l in font[c]]))
    on = lambda x, y: 0 <= x < 32 and 0 <= y < 32 and big[y][x]
    def dot(x, y):
        x, y = x - 3, y - 1
        if on(x, y):
            edge = not on(x - 1, y) or not on(x, y - 1)
            far = not on(x + 1, y) or not on(x, y + 1)
            return 15 if edge else 9 if far else 10 + shade(1 - y / 28, 5, x, y)
        if on(x - 2, y - 2) or on(x - 1, y - 1) or on(x - 3, y - 3): return 1
        return 0
    return dot
def ball(x, y):
    dx, dy = (x - 15.5) / 15, (y - 15.5) / 15
    r = dx * dx + dy * dy
    if r > 1: return 0
    z = math.sqrt(1 - r)
    light = max(0, -dx * .5 - dy * .6 + z * .62)
    stripe = int((math.atan2(dx, z) * 1.0 + dy * .7 + 4) / .62) % 2
    if light > .985: return 15
    return (1 if stripe else 8) + shade(light, 7, x, y)
def weave(x, y):
    """A pattern that repeats every 64 across and 32 down: diamonds, one inside another."""
    a, b = abs((x % 32) - 15.5), abs((y % 32) - 15.5)
    d = a + b
    v = 15.5 - d if d < 15.5 else d - 15.5
    band = int(v / 3.2)
    return 1 + min(band, 4) + (5 if d < 15.5 else 0)

s = rgb('LetterColours', '000000', '181020', '000000', '000000', '000000', '000000', '000000', '000000', '000000', 'A02010', 'D83818', 'E85020', 'F07028', 'F89838', 'F8C060', 'FFFFFF')
s += rgb('BallColours', '000000', '400810', '700C18', 'A01820', 'C82828', 'E84838', 'F87058', 'F8A088', '404868', '606888', '8890A8', 'A8B0C8', 'C8D0E0', 'E0E8F0', 'F0F8F8', 'FFFFFF')
s += rgb('WeaveColours', 'F0E8E0', 'F0E8E0', 'E8E0D8', 'E8D8C8', 'E0D0C0', 'D8C8B8', 'F0E8E0', 'F0E0D0', 'F0D0B8', 'F0C0A0', 'F0B090')
s += rgb('InkColours', '000000', 'B02818', 'F8F8F0')
for c in 'HELO': s += part('Letter' + c, 'sprite', 32, 32, letter(c))
s += part('Ball', 'sprite', 32, 32, ball)
s += part('Weave', 'tile', 32, 32, weave, 'the background, which this is a corner of, over and over')
write('hello.inc', 'Letters, a ball and a pattern.', s)

# MARK: The lake

def ridge(seed, high, rough):
    """How high the hills are, all the way round: it joins up with itself."""
    import random
    r = random.Random(seed)
    waves = [(k, r.random() * 6.28, r.random() / k ** rough) for k in range(1, 24)]
    v = [sum(a * math.sin(k * x / 128 * math.tau + p) for k, p, a in waves) for x in range(128)]
    lo, hi = min(v), max(v)
    return [(q - lo) / (hi - lo) * high for q in v]
def hills(seed, high, rough, snow=False, trees=0):
    h = ridge(seed, high, rough)
    if trees:
        import random
        r = random.Random(seed + 1)
        spikes = [0.0] * 128
        for _ in range(trees):
            at, tall = r.randrange(128), r.uniform(6, 15)
            for d in range(-5, 6):
                # Branches: in and out as it goes up.
                spikes[(at + d) % 128] = max(spikes[(at + d) % 128], tall - abs(d) * 2.9)
        h = [a + b for a, b in zip(h, spikes)]
    def dot(x, y):
        up = 32 - y
        top = h[x % 128]
        if up > top: return 1                       # what's behind
        slope = h[(x + 2) % 128] - h[(x - 2) % 128]
        deep = top - up
        if snow and up > 17 + 2 * math.sin(x) and deep < 9: return 14 + (slope < 0) if slope > -4 else 15
        light = .5 + slope * .13 + .13 * math.sin(x * .9 + y * .7) * math.sin(x * .37 - y * .5)
        if not trees and up < 9 and up / 9 < (BAYER[y % 4][x % 4] + .5) / 16: return 10     # the mist
        return 2 + shade(light, 8, x, y)
    return dot
def sun(x, y):
    dx, dy = x - 31.5, y - 31.5
    r = math.hypot(dx, dy)
    if r < 19: return 1 + shade(1 - r / 24 - dy / 90, 6, x, y)
    glow = (31 - r) / 12
    return 7 if glow > 0 and glow > (BAYER[y % 4][x % 4] + .5) / 16 + .1 else 0
def balloon(x, y):
    dx, dy = (x - 31.5) / 26, (y - 25) / 25
    wide = 1 if dy < 0 else 1 - max(0, dy) ** 2 * .62
    r = (dx / wide) ** 2 + dy ** 2
    if r <= 1 and y < 49:
        z = math.sqrt(1 - r)
        gore = int((math.asin(max(-1, min(1, dx / wide / math.sqrt(max(.001, 1 - min(.999, dy * dy)))))) + 1.5708) / math.pi * 8)
        light = max(0, -dx * .5 - dy * .35 + z * .75)
        if light > .97: return 15
        return (1 if gore % 2 else 7) + shade(light, 6, x, y)
    if 49 <= y < 56 and abs(x - 31.5) in (4.5, 5.5): return 13
    if 56 <= y < 63 and abs(x - 31.5) < 6: return 14 if y == 56 or (x + y) % 3 == 0 else 13
    return 0

s = rgb('SunColours', '000000', 'F87038', 'F88840', 'F8A048', 'F8B858', 'F8D070', 'F8E8A0', 'F0A068')
s += rgb('BalloonColours', '000000', '781020', 'A01828', 'C82830', 'E04038', 'F06848', 'F89878', '786858', '988878', 'B8A898', 'D0C8B8', 'E8E0D0', 'F8F8F0', '583018', '986030', 'FFFFFF')
haze = ['D89080', 'A06888', '684878', '402858']
near = [('905878', 'E0A8A8'), ('684070', 'C08098'), ('382050', '906090'), ('080810', '484060')]
def ramp(a, b, n):
    p = lambda c: [int(c[i:i + 2], 16) for i in (0, 2, 4)]
    a, b = p(a), p(b)
    return [''.join(f'{int(a[k] + (b[k] - a[k]) * i / (n - 1)):02X}' for k in range(3)) for i in range(n)]
SKY = 'E8A080'
for i, (behind, (dark, light)) in enumerate(zip([SKY] + haze, near)):
    # Colour 1 is what's behind them, so that it goes on up without a join. (For the farthest that's the sky.)
    # They fade into the mist at the bottom, which is the next range's colour 1.
    c = ['000000', behind] + ramp(dark, light, 8) + [haze[i]] + ['000000'] * 3 + ['E8C0B8', 'F8F0E8']
    s += rgb(f'Hills{i + 1}Colours', *c)
    # In the water: darker, and bluer
    wet = lambda c: ''.join(f'{int(int(c[k:k + 2], 16) * m + a):02X}' for k, m, a in ((0, .5, 4), (2, .55, 8), (4, .66, 28)))
    s += rgb(f'Hills{i + 1}Deep', *map(wet, c))
for i, (seed, high, rough, snow, trees) in enumerate([(5, 30, 1.0, True, 0), (11, 27, 1.15, False, 0), (23, 24, 1.4, False, 0), (31, 9, 1.6, False, 26)]):
    d = hills(seed, high, rough, snow, trees)
    if i == 0:
        e = d
        d = lambda x, y, e=e: 0 if e(x, y) == 1 else e(x, y)
    s += part(f'Hills{i + 1}', 'tile', 128, 32, d)
def halves(name, dot):
    return part(name, 'sprite', 32, 64, dot) + rows('sprite', 32, 64, lambda x, y: dot(x + 32, y))
s += halves('Sun', sun) + halves('Balloon', balloon)
write('lake.inc', 'Hills, near and far, a sun and a balloon.', s)

# MARK: Firefly

def firefly(frame):
    def dot(x, y):
        # Its light, at the back
        lx, ly = (x - 8) / 7.5, (y - 9) / 5.5
        r = lx * lx + ly * ly
        body = ((x - 18) / 8) ** 2 + ((y - 9.5) / 3.6) ** 2
        head = ((x - 26) / 3.8) ** 2 + ((y - 9) / 3.3) ** 2
        wy = (y - 4) if frame == 0 else (y - 6.5)
        wing = ((x - 16 + wy * .8) / 8) ** 2 + (wy / (3.6 if frame == 0 else 1.7)) ** 2
        if 27 <= x <= 28 and 7 <= y <= 8: return 15
        if head < 1: return 5 if y > 9 else 6
        if wing < 1: return 12 if wing > .62 else 13
        if body < 1: return (4 if x % 4 == 0 else 5) if y > 10 else 6
        if x >= 28 and y == 4 + (x - 28) // 2: return 5
        if r < 1: return 1 + shade(1 - r, 3, x, y) if r > .3 else 15
        return 0
    return dot
def moth(size, open_, boss):
    c = size / 2 - .5
    def dot(x, y):
        dx, dy = (x - c) / c, (y - c) / c
        body = (dx / .16) ** 2 + (dy / .62) ** 2
        if body < 1: return 9 + shade(.8 - dx * 2.2 - (int(dy * 12) % 2) * .3, 4, x, y)
        if dy < -.5 and abs(abs(dx) - (-.35 - dy) * .7) < .06 and dy > -.95: return 9
        ax = abs(dx) / open_
        up = ((ax - .52) / .48) ** 2 + ((dy + .28 - ax * .15) / .5) ** 2
        low = ((ax - .40) / .36) ** 2 + ((dy - .42) / .42) ** 2
        for r, eye in ((up, ((ax - .6) / .17) ** 2 + ((dy + .28) / .17) ** 2), (low, ((ax - .42) / .14) ** 2 + ((dy - .45) / .14) ** 2)):
            if r < 1:
                if eye < .3: return 15
                if eye < 1: return 8 if boss else 7
                if r > .8: return 1
                return 2 + shade(.95 - r * .7 + .15 * math.sin(ax * 22), 5, x, y)
        return 0
    return dot
def spark(x, y):
    r = math.hypot((x - 7.5) / 7, (y - 7.5) / 3.2)
    return 0 if r > 1 else 15 if r < .45 else 3 if r < .75 else 2
def burst(n):
    def dot(x, y):
        dx, dy = x - 15.5, y - 15.5
        r, a = math.hypot(dx, dy), math.atan2(dy, dx)
        out = 6 + n * 4.5 + 2.5 * math.sin(a * 7 + n)
        inner = n * 4.6 - 2
        if r > out or r < inner: return 0
        v = 1 - (r - max(0, inner)) / (out - max(0, inner) + .1)
        return 0 if n > 1 and (x * 7 + y * 13) % (6 - n) == 0 else 1 + shade(v, 4, x, y) if v < .75 else 15
    return dot
def heart(x, y):
    dx, dy = (x - 7.5) / 6.5, (7.5 - y) / 6.5
    v = (dx * dx + dy * dy - .72) ** 3 - dx * dx * dy ** 3
    return 0 if v > 0 else 14 if dx < -.2 and dy > .25 and dx > -.6 else 8 if dy < -.35 else 7

def grass(seed, tall):
    import random
    r = random.Random(seed)
    blades = [(r.randrange(128), r.uniform(.45, 1) * tall, r.uniform(-9, 9), r.uniform(1.2, 2.6), r.randrange(3)) for _ in range(int(130 - tall))]
    def dot(x, y):
        up = 32 - y
        best = 2 if up < tall * .30 else 0
        for at, high, lean, wide, tone in blades:
            if up <= high:
                t = up / high
                mid = at + lean * t * t
                d = min(abs(x - mid + k) for k in (-128, 0, 128))
                if d < wide * (1 - t) + .35: best = max(best, 3 + tone + (2 if t > .75 else 0))
        return best
    return dot
import random
r = random.Random(4)
stars = {(r.randrange(128), r.randrange(64)): r.choice([1, 1, 2, 2, 3]) for _ in range(70)}

s = rgb('FireflyColours', '000000', '486018', '98B028', 'E0F058', '301810', '582818', '885030', '000000', '000000', '000000', '000000', '000000', '6888A8', 'A8C8E0', '000000', 'FFFFFF')
s += rgb('MothColours', '000000', '301028', '582048', '803060', 'A84878', 'D06890', 'F090A8', 'F8D060', 'E02020', '201018', '403028', '705848', 'A08870', '000000', '000000', 'FFFFFF')
s += rgb('QueenColours', '000000', '101838', '203068', '305090', '4878B0', '70A0D0', 'A0D0F0', 'F8D060', 'F06030', '181820', '404050', '707088', 'A8A8C0', '000000', '000000', 'FFFFFF')
s += rgb('BurstColours', '000000', 'A03010', 'E06820', 'F8A830', 'F8E070', '000000', '000000', 'D02030', '801028', '000000', '000000', '000000', '000000', '000000', 'F8A0A0', 'FFFFFF')
s += rgb('GrassFar', '101030', '000000', '182848', '203858', '284868', '305878', '406888', '5080A0')
s += rgb('GrassMiddle', '101030', '182848', '103038', '184848', '206050', '287858', '409868', '60B878')
s += rgb('GrassNear', '101030', '103038', '081018', '0C2020', '103028', '184030', '285840', '387850')
s += rgb('StarColours', '101030', '586098', '98A0D0', 'F8F8F8', '101030', 'F0E8C0', 'D8C890', 'C0A870')
s += rgb('InkColours', '101030', 'F8F0D0', '483060')
for i in (0, 1): s += part(f'Firefly{i + 1}', 'sprite', 32, 16, firefly(i))
for i, o in enumerate((1, .62)): s += part(f'Moth{i + 1}', 'sprite', 32, 32, moth(32, o, False))
s += part('Spark', 'sprite', 16, 16, spark) + part('Heart', 'sprite', 16, 16, heart)
for i in range(3): s += part(f'Burst{i + 1}', 'sprite', 32, 32, burst(i))
for i, o in enumerate((1, .7)): s += halves(f'Queen{i + 1}', moth(64, o, True))
s += part('Stars', 'tile', 128, 64, lambda x, y: stars.get((x, y), 0))
def moon(x, y):
    d = math.hypot(x - 15.5, y - 15.5)
    if d > 14.5: return 0
    if math.hypot(x - 22, y - 12) < 12.5: return 0
    return 5 + shade((d - 6) / 10, 3, x, y)
s += part('Moon', 'tile', 32, 32, moon)
for n, seed, tall in (('Far', 3, 24), ('Middle', 8, 28), ('Near', 15, 31)):
    g = grass(seed, tall)
    # (Colour 1's what's behind it: the ones farther off.)
    s += part('Blades' + n, 'tile', 128, 32, g if n == 'Far' else lambda x, y: g(x, y) or 1)
write('firefly.inc', 'A firefly, moths, grass and stars.', s)
