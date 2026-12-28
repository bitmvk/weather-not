import argparse
import io
import os
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterator
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
SMALL_PICTURES = ROOT / "assets/designs"
SMALL_MAPS = ROOT / "assets/maps"
APP = ROOT / "target/debug/weather-not"
PIXELS_TO_A_POINT = 2
PARTS_OF_A_PICTURE = (8, 10)
MOST_A_PART_DIFFERS_BETWEEN_TWO_GRAPHICS_CHIPS = 4


@dataclass(frozen=True)
class Kind:
    folder: Path
    scene: str
    window: tuple[int, int]
    size: tuple[int, int]
    part_shown: Callable[[Image.Image], Image.Image]

    def files_drawn_from(self, scenes: set[str]) -> list[Path]:
        return sorted(file for file in self.folder.glob("*.webp") if scene(file.stem, self) in scenes)


def top_of_the_page(page: Image.Image) -> Image.Image:
    width, height = SIZE_OF_A_DESIGN
    return page.crop((0, 0, page.width, page.width * height // width))


def middle_of_the_page(page: Image.Image) -> Image.Image:
    width, height = (points * PIXELS_TO_A_POINT for points in SIZE_OF_A_MAP)
    left, top = (page.width - width) // 2, (page.height - height) // 2
    return page.crop((left, top, left + width, top + height))


SIZE_OF_A_DESIGN = (360, 450)
SIZE_OF_A_MAP = (280, 350)
SO_LARGE_THAT_NO_BUTTON_COVERS_THE_MIDDLE = (1000, 1000)
DESIGNS = Kind(SMALL_PICTURES, "small-picture", (360, 640), SIZE_OF_A_DESIGN, top_of_the_page)
MAPS = Kind(SMALL_MAPS, "small-map", SO_LARGE_THAT_NO_BUTTON_COVERS_THE_MIDDLE, SIZE_OF_A_MAP, middle_of_the_page)


def scene(name: str, kind: Kind) -> str:
    design = name.removesuffix("-dark")
    return f"{design}-{kind.scene}{name.removeprefix(design)}"


def on_the_screen(name: str, kind: Kind) -> Image.Image:
    with tempfile.TemporaryDirectory() as folder_without_settings:
        picture = Path(folder_without_settings) / "page.png"
        window = "x".join(map(str, kind.window))
        look = ["--size", window, "--scale", str(PIXELS_TO_A_POINT), "--settle"]
        command = [str(APP), "--scene", scene(name, kind), "--snap", str(picture), *look]
        subprocess.run(command, env=os.environ | {"TMPDIR": folder_without_settings}, check=True, capture_output=True)
        page = Image.open(picture).convert("RGB")
    return kind.part_shown(page).resize(kind.size, Image.Resampling.LANCZOS)


def as_shipped(picture: Image.Image) -> bytes:
    file = io.BytesIO()
    picture.save(file, "WEBP", quality=80, method=6)
    return file.getvalue()


def scenes_of_the_app() -> set[str]:
    listed = subprocess.run([str(APP), "--list-scenes"], check=True, capture_output=True, text=True)
    return set(listed.stdout.split())


def drawn_now() -> Iterator[tuple[Path, bytes]]:
    subprocess.run(["cargo", "build", "--bin", APP.name], cwd=ROOT, check=True)
    scenes = scenes_of_the_app()
    files = [(file, kind) for kind in (DESIGNS, MAPS) for file in kind.files_drawn_from(scenes)]
    with ThreadPoolExecutor(max_workers=4) as pool:
        pictures = pool.map(lambda each: as_shipped(on_the_screen(each[0].stem, each[1])), files)
        yield from zip((file for file, _ in files), pictures, strict=True)


def most_a_part_differs(one: bytes, other: bytes) -> int:
    pictures = [Image.open(io.BytesIO(file)).convert("RGB") for file in (one, other)]
    parts = ImageChops.difference(*pictures).resize(PARTS_OF_A_PICTURE, Image.Resampling.BOX)
    return max(most for _, most in parts.getextrema())


def out_of_date() -> list[str]:
    differences = [(str(file.relative_to(ROOT)), most_a_part_differs(file.read_bytes(), now)) for file, now in drawn_now()]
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
            file = SMALL_MAPS / f"{drawn.stem}.webp"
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
        print(file.relative_to(ROOT), len(now))


if __name__ == "__main__":
    main()
