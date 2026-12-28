import shutil
from collections.abc import Callable
from dataclasses import dataclass

import numpy as np
from PIL import Image

PIECE_SIDE = 450
COARSEST_CELL_DEGREES = 0.4
WEST_EDGE, NORTH_EDGE = -180, 90

RAIN_MM_PER_HOUR = (0.025, 50)
HEAT_CELSIUS = (-70, 60)
WIND_METRES_PER_SECOND = 60

EVERYONE_A_FRAME_CAN_BE_BY = ("noaa", "ecmwf", "dwd", "both")


def rain_to_scale(mm):
    driest, wettest = RAIN_MM_PER_HOUR
    return np.log(np.maximum(mm, driest) / driest) / np.log(wettest / driest)


def rain_from_scale(part):
    driest, wettest = RAIN_MM_PER_HOUR
    return driest * (wettest / driest) ** part


def heat_to_scale(celsius):
    coldest, hottest = HEAT_CELSIUS
    return (celsius - coldest) / (hottest - coldest)


def signed_wind_to_scale(speed):
    return 0.5 + speed / (2 * WIND_METRES_PER_SECOND)


def gusts_to_scale(speed):
    return speed / WIND_METRES_PER_SECOND


def unchanged(part):
    return part


@dataclass(frozen=True)
class Layer:
    name: str
    to_scale: Callable
    steps_told_apart: int
    forecast_level: int
    breaks_apps_up_to_alpha_20: bool = False


LAYERS = {
    layer.name: layer
    for layer in (
        Layer("rain", rain_to_scale, 63, forecast_level=2),
        Layer("clouds", unchanged, 63, forecast_level=1),
        Layer("temperature", heat_to_scale, 255, forecast_level=2),
        Layer("wind", signed_wind_to_scale, 255, forecast_level=1),
        Layer("gusts", gusts_to_scale, 127, forecast_level=1, breaks_apps_up_to_alpha_20=True),
        Layer("humidity", unchanged, 50, forecast_level=1, breaks_apps_up_to_alpha_20=True),
    )
}


@dataclass(frozen=True)
class Grid:
    planes: list
    step: float
    north: float = NORTH_EDGE
    west: float = WEST_EDGE


def cell_degrees(level):
    return COARSEST_CELL_DEGREES / 2**level


def level_with_cells_of(degrees):
    level = round(np.log2(COARSEST_CELL_DEGREES / degrees))
    assert np.isclose(cell_degrees(level), degrees), f"no level has cells of {degrees} degrees"
    return level


def resampled(plane, grid, level):
    cell = cell_degrees(level)
    across, down = 2 * PIECE_SIDE * 2**level, PIECE_SIDE * 2**level
    room_past_date_line = int(np.ceil(cell / grid.step)) + 1
    room = (room_past_date_line, room_past_date_line)
    padded = np.pad(np.pad(plane, ((0, 0), room), mode="wrap"), (room, (0, 0)), mode="edge")
    left = (WEST_EDGE - cell / 2 - (grid.west - grid.step / 2)) / grid.step + room_past_date_line
    top = ((grid.north + grid.step / 2) - (NORTH_EDGE + cell / 2)) / grid.step + room_past_date_line
    box = (left, top, left + across * cell / grid.step, top + down * cell / grid.step)
    is_finer_than_grid = cell < grid.step * 0.99
    way = Image.Resampling.BILINEAR if is_finer_than_grid else Image.Resampling.BOX
    return np.asarray(Image.fromarray(padded.astype("f4")).resize((across, down), way, box))


def piece_name(level, x, y):
    return f"{level}-{x}-{y}.webp"


def write(folder, layer_name, grid, deepest):
    unfinished = folder.with_name(folder.name + ".part")
    shutil.rmtree(unfinished, ignore_errors=True)
    unfinished.mkdir(parents=True)
    to_scale, steps = LAYERS[layer_name].to_scale, LAYERS[layer_name].steps_told_apart
    for level in range(deepest + 1):
        parts = [np.clip(to_scale(resampled(plane, grid, level)), 0, 1) for plane in grid.planes]
        planes = [((part * steps).round() / steps * 255).round().astype("u1") for part in parts]
        for y in range(2**level):
            for x in range(2 ** (level + 1)):
                cut = np.s_[y * PIECE_SIDE : (y + 1) * PIECE_SIDE, x * PIECE_SIDE : (x + 1) * PIECE_SIDE]
                piece = Image.fromarray(np.vstack([plane[cut] for plane in planes]))
                path = unfinished / piece_name(level, x, y)
                piece.convert("RGB").save(path, lossless=True, quality=50, method=3)
    shutil.rmtree(folder, ignore_errors=True)
    unfinished.rename(folder)


def read_level(folder, level):
    def piece(x, y):
        return np.asarray(Image.open(folder / piece_name(level, x, y)))[..., 0]

    rows = [np.hstack([piece(x, y) for x in range(2 ** (level + 1))]) for y in range(2**level)]
    return np.vstack(rows).astype("f4") / 255


def frame(time, path, level, by, seen=False):
    assert by in EVERYONE_A_FRAME_CAN_BE_BY, by
    return {"time": time, "path": path, "level": level, "seen": seen, "by": by}
