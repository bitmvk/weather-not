import subprocess
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).parent.parent
PICTURES_IN_ANDROIDS_WIDGET_LIST = ROOT / "android/res/drawable-nodpi"

with tempfile.TemporaryDirectory() as folder:
    subprocess.run(["cargo", "run", "--example", "widget", "--", "previews", folder], cwd=ROOT, check=True)
    for picture in sorted(Path(folder).glob("*.png")):
        small = PICTURES_IN_ANDROIDS_WIDGET_LIST / f"{picture.stem}.webp"
        Image.open(picture).save(small, quality=92, method=6)
        print(small.name, small.stat().st_size)
