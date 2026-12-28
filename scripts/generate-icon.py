import math
import struct
import zlib
from pathlib import Path

SCALE = 4
SIZE = 256


def inside_polygon(x, y, points):
    inside = False
    previous = points[-1]
    for current in points:
        x1, y1 = previous
        x2, y2 = current
        if (y1 > y) != (y2 > y):
            crossing = (x2 - x1) * (y - y1) / (y2 - y1) + x1
            if x < crossing:
                inside = not inside
        previous = current
    return inside


def ellipse(x, y, cx, cy, rx, ry, angle=0):
    radians = math.radians(angle)
    dx = x - cx
    dy = y - cy
    rotated_x = dx * math.cos(radians) + dy * math.sin(radians)
    rotated_y = -dx * math.sin(radians) + dy * math.cos(radians)
    return (rotated_x / rx) ** 2 + (rotated_y / ry) ** 2 <= 1


def segment_distance(x, y, x1, y1, x2, y2):
    dx = x2 - x1
    dy = y2 - y1
    length = dx * dx + dy * dy
    if length == 0:
        return math.hypot(x - x1, y - y1)
    position = max(0, min(1, ((x - x1) * dx + (y - y1) * dy) / length))
    return math.hypot(x - (x1 + position * dx), y - (y1 + position * dy))


def path_distance(x, y, points):
    return min(
        segment_distance(x, y, *start, *end)
        for start, end in zip(points, points[1:])
    )


def render(size):
    scale = size / 64
    pixels = bytearray([244, 240, 230] * size * size)
    fringe = [(17, 20), (24, 13), (31, 18), (39, 13), (46, 21), (45, 31), (49, 38), (43, 43), (40, 51), (34, 47), (28, 54), (24, 47), (16, 49), (17, 41), (11, 36), (16, 30)]
    left_horn = [(25, 24), (16, 24), (8, 21), (3, 15), (8, 16), (17, 17), (26, 18), (28, 27)]
    right_horn = [(39, 19), (48, 17), (56, 16), (62, 12), (60, 20), (53, 26), (42, 29), (38, 26)]
    left_outline = [(25, 25), (15, 25), (7, 22), (2, 14), (8, 15), (17, 16), (27, 17), (29, 28)]
    right_outline = [(39, 18), (49, 16), (57, 15), (63, 11), (61, 21), (53, 27), (42, 30), (38, 27)]
    left_tuft = [(14, 26), (9, 31), (14, 34), (10, 40), (16, 42), (18, 35)]
    right_tuft = [(50, 25), (55, 31), (50, 35), (54, 41), (48, 44), (46, 35)]
    strands = [
        [(21, 20), (18, 29), (22, 36), (20, 44)],
        [(29, 18), (26, 28), (30, 35), (28, 45)],
        [(38, 19), (35, 28), (39, 35), (37, 44)],
        [(45, 23), (43, 31), (46, 38)],
    ]

    def paint(x, y, color):
        offset = (y * size + x) * 3
        pixels[offset : offset + 3] = bytes(color)

    for y in range(size):
        for x in range(size):
            px = (x + 0.5) / scale
            py = (y + 0.5) / scale
            if ellipse(px, py, 13, 30, 7, 4, 25) or ellipse(px, py, 52, 29, 7, 4, -25):
                paint(x, y, (154, 95, 60))
            if inside_polygon(px, py, left_outline) or inside_polygon(px, py, right_outline):
                paint(x, y, (73, 54, 42))
            if inside_polygon(px, py, left_horn) or inside_polygon(px, py, right_horn):
                paint(x, y, (232, 220, 196))
            if ellipse(px, py, 32, 35, 21, 22):
                paint(x, y, (73, 54, 42))
            if ellipse(px, py, 32, 35, 20, 21):
                paint(x, y, (154, 95, 60))
            if inside_polygon(px, py, left_tuft) or inside_polygon(px, py, right_tuft):
                paint(x, y, (154, 95, 60))
            if inside_polygon(px, py, fringe):
                paint(x, y, (116, 71, 47))
            if any(path_distance(px, py, line) < 0.9 for line in strands):
                paint(x, y, (193, 138, 90))
            if ellipse(px, py, 29, 49, 11.5, 7.5):
                paint(x, y, (217, 185, 140))
            if ellipse(px, py, 24, 46, 5.5, 4):
                paint(x, y, (91, 70, 56))
            if ellipse(px, py, 22, 45, 0.9, 0.7) or ellipse(px, py, 26, 45, 0.9, 0.7):
                paint(x, y, (217, 185, 140))
            if ellipse(px, py, 40, 39, 2.1, 2.1):
                paint(x, y, (73, 54, 42))
            if ellipse(px, py, 40.7, 38.3, 0.7, 0.7):
                paint(x, y, (255, 250, 240))
            if path_distance(px, py, [(35, 27), (32, 36), (37, 43)]) < 1.5 or path_distance(px, py, [(44, 27), (47, 35), (43, 42)]) < 1.5:
                paint(x, y, (116, 71, 47))
            if path_distance(px, py, [(24, 54), (29, 56), (34, 53)]) < 0.7:
                paint(x, y, (73, 54, 42))
    return pixels


def downsample(pixels, source, target):
    ratio = source // target
    output = bytearray(target * target * 3)
    for y in range(target):
        for x in range(target):
            for channel in range(3):
                values = []
                for dy in range(ratio):
                    for dx in range(ratio):
                        offset = ((y * ratio + dy) * source + x * ratio + dx) * 3 + channel
                        values.append(pixels[offset])
                offset = (y * target + x) * 3 + channel
                output[offset] = sum(values) // len(values)
    return output


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)


def write_png(path, pixels, size):
    rgba = bytearray()
    for offset in range(0, len(pixels), 3):
        rgba.extend(pixels[offset : offset + 3])
        rgba.append(255)
    raw = b"".join(b"\x00" + rgba[y * size * 4 : (y + 1) * size * 4] for y in range(size))
    data = b"\x89PNG\r\n\x1a\n"
    data += chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(raw, 9))
    data += chunk(b"IEND", b"")
    path.write_bytes(data)


root = Path(__file__).resolve().parent.parent
source = render(SIZE * SCALE)
pixels = downsample(source, SIZE * SCALE, SIZE)
output = root / "crates" / "hive-desktop" / "icons" / "icon.png"
output.parent.mkdir(parents=True, exist_ok=True)
write_png(output, pixels, SIZE)
print(output)
