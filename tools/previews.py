#!/usr/bin/env python3
"""Draws the pictures in Android's list of widgets, as WebP, which is a seventh the size of PNG.

    python3 tools/previews.py

Needs Pillow.
"""

import subprocess
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).parent.parent
PICTURES = ROOT / "android/res/drawable-nodpi"

with tempfile.TemporaryDirectory() as folder:
    subprocess.run(["cargo", "run", "--example", "widget", "--", "previews", folder], cwd=ROOT, check=True)
    for picture in sorted(Path(folder).glob("*.png")):
        small = PICTURES / f"{picture.stem}.webp"
        Image.open(picture).save(small, quality=92, method=6)
        print(small.name, small.stat().st_size)
