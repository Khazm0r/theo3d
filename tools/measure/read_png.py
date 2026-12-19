"""Independent read-only decoder for Theo test images using just the standard library."""
from dataclasses import dataclass
from math import sqrt
from pathlib import Path
from struct import unpack
import zlib


@dataclass(frozen=True)
class Pixels:
    width: int
    height: int
    bits: int
    kind: int
    bpp: int
    srgb: bool
    data: bytes

    def at(self, x, y):
        assert 0 <= x < self.width and 0 <= y < self.height
        i = (self.width * y + x) * self.bpp
        return self.data[i : i + self.bpp]


def paeth(a, b, c):
    z = a + b - c
    da, db, dc = abs(z - a), abs(z - b), abs(z - c)
    if da <= db and da <= dc:
        return a
    if db <= dc:
        return b
    return c


def read(path):
    raw = Path(path).read_bytes()
    assert raw[:8] == bytes.fromhex("89504e470d0a1a0a")
    p, header, srgb = 8, None, False
    stream = bytearray()
    while p < len(raw):
        n = int.from_bytes(raw[p : p + 4], "big")
        kind = raw[p + 4 : p + 8]
        payload = raw[p + 8 : p + 8 + n]
        crc = int.from_bytes(raw[p + 8 + n : p + 12 + n], "big")
        assert zlib.crc32(kind + payload) == crc, (kind, "CRC")
        p += 12 + n
        if kind == b"IHDR":
            assert p == 33 and header is None
            header = unpack(">IIBBBBB", payload)
        elif kind == b"IDAT":
            stream.extend(payload)
        elif kind == b"sRGB":
            assert n == 1 and payload[0] <= 3 and not srgb
            srgb = True
        elif kind == b"IEND":
            assert n == 0 and p == len(raw)
            break
        else:
            assert kind[0] & 32, kind
    else:
        raise AssertionError("missing IEND")
    w, h, depth, typ, c, f, interlace = header
    assert (c, f, interlace) == (0, 0, 0)
    assert 0 < w <= 8192 and 0 < h <= 8192 and w * h <= 2**24
    assert depth in (8, 16)
    bpp = {0: 1, 2: 3, 4: 2, 6: 4}[typ] * (depth // 8)
    width = bpp * w
    dec = zlib.decompressobj()
    source = dec.decompress(stream, h * (width + 1) + 1)
    assert len(source) == h * (width + 1) and dec.eof and not dec.unused_data
    pixels = bytearray(width * h)
    prev = bytearray(width)
    for y in range(h):
        start = y * (width + 1)
        mode = source[start]
        row = bytearray(source[start + 1 : start + 1 + width])
        assert mode <= 4
        if mode:
            for i, v in enumerate(row):
                a = row[i - bpp] if i >= bpp else 0
                b = prev[i]
                if mode == 1:
                    predictor = a
                elif mode == 2:
                    predictor = b
                elif mode == 3:
                    predictor = (a + b) // 2
                else:
                    predictor = paeth(a, b, prev[i - bpp] if i >= bpp else 0)
                row[i] = (v + predictor) & 255
        pixels[y * width : (y + 1) * width] = row
        prev = row
    return Pixels(w, h, depth, typ, bpp, srgb, bytes(pixels))


def error_rgb(image, reference):
    assert (image.width, image.height) == (reference.width, reference.height)
    assert image.srgb and reference.srgb and image.bpp == reference.bpp == 4
    count, delta, square, largest = 0, 0, 0, 0
    for i, (x, y) in enumerate(zip(image.data, reference.data)):
        if i % 4 == 3:
            continue
        d = abs(x - y)
        count += 1
        delta += d
        square += d * d
        largest = max(largest, d)
    return dict(mae=round(delta / count, 5), rmse=round(sqrt(square / count), 5), peak=largest)


if __name__ == "__main__":
    from sys import argv

    reference = read(argv[1])
    for name in argv[2:]:
        print(name, error_rgb(read(name), reference))
