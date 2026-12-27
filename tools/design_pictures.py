import argparse
import io
import os
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
SMALL_PICTURES = ROOT / "assets/designs"
SMALL_MAPS_FROM_THE_NETWORK = ROOT / "assets/maps"
APP = ROOT / "target/debug/weather-not"
WINDOW = "360x640"
SIZE = (360, 450)
PARTS_OF_A_PICTURE = (8, 10)
MOST_A_PART_DIFFERS_BETWEEN_TWO_GRAPHICS_CHIPS = 4


def scene(name: str) -> str:
    design = name.removesuffix("-dark")
    return f"{design}-small-picture{name.removeprefix(design)}"


def home_screen(name: str) -> Image.Image:
    with tempfile.TemporaryDirectory() as folder_without_settings:
        picture = Path(folder_without_settings) / "home.png"
        command = [str(APP), "--scene", scene(name), "--snap", str(picture), "--size", WINDOW, "--scale", "2", "--settle"]
        subprocess.run(command, env=os.environ | {"TMPDIR": folder_without_settings}, check=True, capture_output=True)
        home = Image.open(picture).convert("RGB")
    width, height = SIZE
    return home.crop((0, 0, home.width, home.width * height // width)).resize(SIZE, Image.Resampling.LANCZOS)


def as_shipped(picture: Image.Image) -> bytes:
    file = io.BytesIO()
    picture.save(file, "WEBP", quality=80, method=6)
    return file.getvalue()


def drawn_now() -> Iterator[tuple[Path, bytes]]:
    subprocess.run(["cargo", "build", "--bin", APP.name], cwd=ROOT, check=True)
    files = sorted(SMALL_PICTURES.glob("*.webp"))
    with ThreadPoolExecutor(max_workers=4) as pool:
        yield from zip(files, pool.map(lambda file: as_shipped(home_screen(file.stem)), files), strict=True)


def most_a_part_differs(one: bytes, other: bytes) -> int:
    pictures = [Image.open(io.BytesIO(file)).convert("RGB") for file in (one, other)]
    parts = ImageChops.difference(*pictures).resize(PARTS_OF_A_PICTURE, Image.Resampling.BOX)
    return max(most for _, most in parts.getextrema())


def out_of_date() -> list[str]:
    differences = [(file.name, most_a_part_differs(file.read_bytes(), now)) for file, now in drawn_now()]
    return [
        f"{name}: a part differs by {difference} of 255"
        for name, difference in differences
        if difference > MOST_A_PART_DIFFERS_BETWEEN_TWO_GRAPHICS_CHIPS
    ]


def stop_if_out_of_date() -> None:
    if old := out_of_date():
        sys.exit("The small pictures no longer show the designs. Run tools/design_pictures.py.\n" + "\n".join(old))


def draw_the_small_maps_from_the_network() -> None:
    with tempfile.TemporaryDirectory() as folder:
        draw = ["cargo", "run", "--example", "map", "--", "--small-pictures", folder]
        subprocess.run(draw, cwd=ROOT, check=True)
        for drawn in sorted(Path(folder).glob("*.ppm")):
            file = SMALL_MAPS_FROM_THE_NETWORK / f"{drawn.stem}.webp"
            file.write_bytes(as_shipped(Image.open(drawn)))
            print(file.name, file.stat().st_size)


def main() -> None:
    arguments = argparse.ArgumentParser()
    arguments.add_argument("--only-check", action="store_true")
    arguments.add_argument("--maps", action="store_true", help="only draw the street and satellite maps, from the network")
    chosen = arguments.parse_args()
    if chosen.only_check:
        stop_if_out_of_date()
        return
    if chosen.maps:
        draw_the_small_maps_from_the_network()
        return
    for file, now in drawn_now():
        file.write_bytes(now)
        print(file.name, len(now))


if __name__ == "__main__":
    main()
