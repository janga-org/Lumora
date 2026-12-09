"""Draw the Lumora icon (1024x1024 PNG) with no dependencies.

A deep night-blue squircle, a luminous ring whose color runs from cyan
through violet to gold (the "lumen"), and inside it a terminal prompt:
a chevron and a glowing block cursor.

Usage: python3 make_icon.py out.png
"""
import math, struct, sys, zlib

N = 1024
C = 512.0


def clamp(v, a=0.0, b=1.0):
    return a if v < a else b if v > b else v


def mix(c1, c2, t):
    return tuple(c1[i] + (c2[i] - c1[i]) * t for i in range(3))


def over(base, color, a):
    return mix(base, color, clamp(a))


def sd_squircle(x, y, r, n=5.0):
    # superellipse |x|^n + |y|^n = r^n, distance approximated by scaling
    ax, ay = abs(x - C) / r, abs(y - C) / r
    v = (ax ** n + ay ** n) ** (1.0 / n)
    return (v - 1.0) * r


def sd_segment(x, y, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    t = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy))
    return math.hypot(x - ax - t * dx, y - ay - t * dy)


def sd_round_rect(x, y, cx, cy, hw, hh, r):
    qx = abs(x - cx) - (hw - r)
    qy = abs(y - cy) - (hh - r)
    return math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - r


CYAN = (94, 231, 255)
VIOLET = (164, 112, 255)
GOLD = (255, 200, 97)
WHITE = (246, 244, 255)
TOP = (34, 40, 86)
BOTTOM = (10, 12, 28)


def ring_color(ang):
    # angle 0 at top-left, going clockwise: cyan -> violet -> gold -> cyan
    t = (ang % (2 * math.pi)) / (2 * math.pi)
    stops = [(0.0, CYAN), (0.35, VIOLET), (0.7, GOLD), (1.0, CYAN)]
    for (t0, c0), (t1, c1) in zip(stops, stops[1:]):
        if t <= t1:
            return mix(c0, c1, (t - t0) / (t1 - t0))
    return CYAN


rows = []
R_RING, W_RING = 300.0, 34.0
for y in range(N):
    row = bytearray([0])
    for x in range(N):
        fx, fy = x + 0.5, y + 0.5
        d = sd_squircle(fx, fy, 430.0)
        a = clamp(0.5 - d)
        if a <= 0:
            row += b"\0\0\0\0"
            continue
        t = fy / N
        col = mix(TOP, BOTTOM, t)
        # soft aurora wash in the upper half
        aur = math.exp(-((fx - 380) ** 2) / (2 * 260 ** 2) - ((fy - 300) ** 2) / (2 * 170 ** 2))
        col = over(col, (70, 60, 160), aur * 0.45)
        # warm glow under the prompt
        dist = math.hypot(fx - C, fy - C)
        col = over(col, GOLD, math.exp(-(dist ** 2) / (2 * 210 ** 2)) * 0.18)
        # ring halo + ring
        ang = math.atan2(fy - C, fx - C) + math.pi * 0.75
        rc = ring_color(ang)
        dr = abs(dist - R_RING)
        col = over(col, rc, math.exp(-(dr ** 2) / (2 * 34 ** 2)) * 0.45)
        col = over(col, rc, clamp(0.5 - (dr - W_RING / 2)))
        # specular sparkle on the ring (top-left)
        sp = math.exp(-((fx - 300) ** 2 + (fy - 300) ** 2) / (2 * 26 ** 2))
        col = over(col, WHITE, sp * 0.9)
        # prompt chevron
        dc = min(sd_segment(fx, fy, 392, 420, 498, 512), sd_segment(fx, fy, 498, 512, 392, 604)) - 26
        col = over(col, WHITE, clamp(0.5 - dc))
        # block cursor with glow
        du = sd_round_rect(fx, fy, 600, 560, 50, 44, 12)
        col = over(col, GOLD, math.exp(-max(du, 0) ** 2 / (2 * 22 ** 2)) * 0.55)
        col = over(col, GOLD, clamp(0.5 - du))
        # glass highlight on the top edge
        edge = clamp(1.0 - abs(d + 4) / 4) * 0.35 * (1 - t)
        col = over(col, (255, 255, 255), edge)
        row += bytes([int(col[0]), int(col[1]), int(col[2]), int(a * 255)])
    rows.append(bytes(row))


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)


png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", N, N, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
open(sys.argv[1], "wb").write(png)
