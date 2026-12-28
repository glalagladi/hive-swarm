import math
import struct
import zlib
from pathlib import Path

SCALE = 2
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


def hexagon(cx, cy, radius):
    return [
        (
            cx + radius * math.cos(math.radians(30 + index * 60)),
            cy + radius * math.sin(math.radians(30 + index * 60)),
        )
        for index in range(6)
    ]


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


def render(size):
    scale = size / SIZE
    outer = hexagon(128 * scale, 128 * scale, 102 * scale)
    inner = hexagon(128 * scale, 128 * scale, 93 * scale)
    pixels = bytearray([244, 240, 230] * size * size)

    def paint(x, y, color):
        offset = (y * size + x) * 3
        pixels[offset : offset + 3] = bytes(color)

    for y in range(size):
        for x in range(size):
            px = x + 0.5
            py = y + 0.5
            if inside_polygon(px, py, outer):
                paint(x, y, (45, 42, 38))
            if inside_polygon(px, py, inner):
                paint(x, y, (242, 193, 78))
            if ellipse(px, py, 112 * scale, 83 * scale, 30 * scale, 17 * scale, 28) or ellipse(
                px, py, 154 * scale, 80 * scale, 27 * scale, 16 * scale, -24
            ):
                paint(x, y, (255, 252, 244))
            if ellipse(px, py, 132 * scale, 139 * scale, 49 * scale, 35 * scale):
                paint(x, y, (45, 42, 38))
            if ellipse(px, py, 132 * scale, 139 * scale, 44 * scale, 30 * scale):
                paint(x, y, (242, 193, 78))
                if 116 * scale <= px <= 124 * scale or 140 * scale <= px <= 148 * scale:
                    paint(x, y, (45, 42, 38))
            if ellipse(px, py, 88 * scale, 131 * scale, 25 * scale, 25 * scale):
                paint(x, y, (45, 42, 38))
            if ellipse(px, py, 80 * scale, 123 * scale, 5 * scale, 5 * scale):
                paint(x, y, (255, 252, 244))
            if ellipse(px, py, 79 * scale, 123 * scale, 2 * scale, 2 * scale):
                paint(x, y, (45, 42, 38))
            if segment_distance(px, py, 78 * scale, 110 * scale, 66 * scale, 88 * scale) < 2.5 * scale or segment_distance(
                px, py, 66 * scale, 88 * scale, 56 * scale, 92 * scale
            ) < 2.5 * scale:
                paint(x, y, (45, 42, 38))
            if ellipse(px, py, 54 * scale, 92 * scale, 5 * scale, 5 * scale):
                paint(x, y, (45, 42, 38))
            mouth_y = 142 * scale - 0.08 * (px - 84 * scale) ** 2 / scale
            if 76 * scale <= px <= 92 * scale and abs(py - mouth_y) < 1.8 * scale:
                paint(x, y, (242, 193, 78))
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
