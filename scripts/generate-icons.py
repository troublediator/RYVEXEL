#!/usr/bin/env python3
"""Write temporary graphite PNG icons. Not a final product mark."""

from __future__ import annotations

import struct
import zlib
from pathlib import Path


def chunk(tag: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)


def write_png(path: Path, size: int) -> None:
    rows = []
    for y in range(size):
        row = bytearray([0])
        for x in range(size):
            inset = size // 8
            inside = inset <= x < size - inset and inset <= y < size - inset
            if inside:
                row.extend((111, 140, 255, 255))
            else:
                row.extend((18, 20, 26, 255))
        rows.append(bytes(row))
    raw = b"".join(rows)
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    path.write_bytes(png)


def main() -> None:
    root = Path(__file__).resolve().parents[1] / "src-tauri" / "icons"
    root.mkdir(parents=True, exist_ok=True)
    write_png(root / "32x32.png", 32)
    write_png(root / "128x128.png", 128)
    write_png(root / "icon.png", 256)


if __name__ == "__main__":
    main()
