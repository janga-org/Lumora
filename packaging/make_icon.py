"""Draw the Lumora icon (1024x1024 PNG) with no dependencies.
Usage: python3 make_icon.py out.png"""
import math, struct, sys, zlib

N = 1024
def clamp(v): return max(0.0, min(1.0, v))

def sd_round_rect(x, y, cx, cy, hw, hh, r):
    qx = abs(x - cx) - (hw - r); qy = abs(y - cy) - (hh - r)
    return math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - r

def sd_segment(x, y, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    t = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy))
    return math.hypot(x - ax - t * dx, y - ay - t * dy)

gold = (240, 198, 116)
pale = (216, 222, 233)
rows = []
for y in range(N):
    row = bytearray([0])
    for x in range(N):
        fx, fy = x + 0.5, y + 0.5
        d = sd_round_rect(fx, fy, 512, 512, 412, 412, 92)
        a = clamp(0.5 - d)
        if a <= 0:
            row += b"\0\0\0\0"; continue
        t = fy / N
        r, g, b = 27 + 14 * (1 - t), 30 + 18 * (1 - t), 38 + 34 * (1 - t)
        # soft glow behind the prompt
        glow = math.exp(-((fx - 470) ** 2 + (fy - 540) ** 2) / (2 * 230 ** 2)) * 0.35
        r, g, b = r + (gold[0] - r) * glow * 0.5, g + (gold[1] - g) * glow * 0.5, b + (gold[2] - b) * glow * 0.4
        # chevron ›
        dc = min(sd_segment(fx, fy, 300, 380, 470, 512), sd_segment(fx, fy, 470, 512, 300, 644)) - 38
        c = clamp(0.5 - dc)
        r, g, b = r + (gold[0] - r) * c, g + (gold[1] - g) * c, b + (gold[2] - b) * c
        # cursor bar _
        du = sd_round_rect(fx, fy, 640, 640, 120, 32, 20)
        u = clamp(0.5 - du)
        r, g, b = r + (pale[0] - r) * u, g + (pale[1] - g) * u, b + (pale[2] - b) * u
        # thin top highlight on the edge
        edge = clamp(1.0 - abs(d + 3) / 3) * 0.25 * (1 - t)
        r, g, b = r + (255 - r) * edge, g + (255 - g) * edge, b + (255 - b) * edge
        row += bytes([int(r), int(g), int(b), int(a * 255)])
    rows.append(bytes(row))

def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", N, N, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
open(sys.argv[1], "wb").write(png)
