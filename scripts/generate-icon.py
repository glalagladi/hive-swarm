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
    head = [(17, 17), (25, 13), (32, 16), (40, 13), (48, 20), (50, 32), (46, 39), (48, 48), (40, 50), (36, 58), (28, 54), (20, 58), (17, 50), (10, 47), (13, 38), (9, 31), (14, 25)]
    outline = [(32 + (x - 32) * 1.09, 35 + (y - 35) * 1.09) for x, y in head]
    left_horn = [(23, 18), (15, 15), (10, 10), (12, 5)]
    right_horn = [(41, 18), (49, 11), (55, 12), (58, 16)]
    fringe = [[(20, 18), (22, 36)], [(29, 17), (28, 39)], [(38, 17), (36, 37)], [(45, 22), (41, 38)]]

    def paint(x, y, color):
        offset = (y * size + x) * 3
        pixels[offset : offset + 3] = bytes(color)

    for y in range(size):
        for x in range(size):
            px = (x + 0.5) / scale
            py = (y + 0.5) / scale
            if ellipse(px, py, 14, 28, 6, 3, 25) or ellipse(px, py, 50, 28, 6, 3, -25):
                paint(x, y, (155, 106, 69))
            if path_distance(px, py, left_horn) < 2.8 or path_distance(px, py, right_horn) < 2.8:
                paint(x, y, (73, 54, 42))
            if path_distance(px, py, left_horn) < 2.1 or path_distance(px, py, right_horn) < 2.1:
                paint(x, y, (232, 220, 196))
            if inside_polygon(px, py, outline):
                paint(x, y, (73, 54, 42))
            if inside_polygon(px, py, head):
                paint(x, y, (128, 84, 58))
            if any(path_distance(px, py, line) < 1.1 for line in fringe):
                paint(x, y, (189, 139, 95))
            if ellipse(px, py, 29, 46, 15, 10):
                paint(x, y, (217, 185, 140))
            if ellipse(px, py, 24, 43, 7, 5):
                paint(x, y, (91, 70, 56))
            if ellipse(px, py, 22, 42, 0.8, 0.8) or ellipse(px, py, 26, 42, 0.8, 0.8):
                paint(x, y, (217, 185, 140))
            if ellipse(px, py, 39, 36, 2.5, 2.5):
                paint(x, y, (73, 54, 42))
            if ellipse(px, py, 39.7, 35.3, 0.8, 0.8):
                paint(x, y, (255, 250, 240))
            if path_distance(px, py, [(23, 50), (29, 52), (35, 49)]) < 0.7:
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
