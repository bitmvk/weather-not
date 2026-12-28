from collections.abc import Callable
from dataclasses import dataclass

import numpy as np
from scipy.ndimage import map_coordinates

from . import ecmwf
from .clock import FORECAST_STEPS_EVERY, HOUR, rounded_down, stamp
from .pyramid import LAYERS, level_with_cells_of, rain_from_scale, read_level, unchanged

LAST_PICTURE_SHOWS_FOR = 6 * HOUR
LEVEL_LIKE_THE_FORECAST = level_with_cells_of(ecmwf.SURFACE_STEP_DEGREES)
METRES_PER_DEGREE = 111_195
NARROWEST_DEGREE_EAST = 0.1


def trust_in_rain_satellites(rows, freshness):
    latitude = (90 - ecmwf.SURFACE_STEP_DEGREES * np.arange(rows, dtype="f4"))[:, None]
    where_rain_is_seen = np.clip(np.minimum(68 - latitude, latitude + 60) / 6, 0, 1)
    where_drizzle_and_snow_are_rare = np.clip((45 - np.abs(latitude)) / 20, 0, 1)
    return where_rain_is_seen, np.maximum(freshness, where_drizzle_and_snow_are_rare) * where_rain_is_seen


def trust_everywhere(rows, freshness):
    return np.float32(1), np.float32(1)


@dataclass(frozen=True)
class Seen:
    carried_by_wind_at_hectopascals: int
    from_scale: Callable
    trust_and_likeness_by_row: Callable


SEEN_LAYERS = {
    "rain": Seen(
        carried_by_wind_at_hectopascals=700,
        from_scale=rain_from_scale,
        trust_and_likeness_by_row=trust_in_rain_satellites,
    ),
    "clouds": Seen(
        carried_by_wind_at_hectopascals=500,
        from_scale=unchanged,
        trust_and_likeness_by_row=trust_everywhere,
    ),
}


class LastPicture:
    def __init__(self, layer, root, frame, run, kept):
        self.layer, self.time, self.file = layer, frame["time"], kept.folder / f"last-{layer}.npz"
        seen = read_level(root / frame["path"], LEVEL_LIKE_THE_FORECAST)
        seen_with_south_pole = np.vstack([seen, seen[-1:]])
        hours = max(rounded_down(self.time - run, FORECAST_STEPS_EVERY) // HOUR, 0)
        wind = ecmwf.high_wind_east_and_north(kept, run, hours, SEEN_LAYERS[layer].carried_by_wind_at_hectopascals)
        np.savez(self.file, seen=seen_with_south_pole, wind=wind)

    def lead_into(self, forecast, t):
        with np.load(self.file) as file:
            seen, wind = file["seen"], file["wind"]
        expected = np.clip(LAYERS[self.layer].to_scale(forecast), 0, 1).astype("f4")
        freshness = np.float32(np.clip(1 - (t - self.time) / LAST_PICTURE_SHOWS_FOR, 0, 1))
        trust, alike = SEEN_LAYERS[self.layer].trust_and_likeness_by_row(len(forecast), freshness)
        expected += (with_as_much_as(seen, expected) - expected) * alike
        if freshness > 0:
            part = freshness * trust
            mix = carried_by_wind(seen, wind, t - self.time) * part + expected * (1 - part)
            expected = with_as_much_as(expected, mix)
        return SEEN_LAYERS[self.layer].from_scale(expected)


def is_seen(last_pictures, layer, t):
    return layer in last_pictures and t <= last_pictures[layer].time


def path_that_changes_with_the_last_picture(last_pictures, layer, name, t):
    if layer not in last_pictures:
        return f"{layer}/{name}"
    seen = last_pictures[layer].time
    is_picture_mixed_in = t < seen + LAST_PICTURE_SHOWS_FOR
    return f"{layer}/{name}-" + (f"after-{stamp(seen, '%Y%m%d%H%M')}" if is_picture_mixed_in else "alike")


def interpolated(values, down, across):
    return map_coordinates(values, [down, across], order=1, mode="grid-wrap")


def carried_by_wind(grid, wind, seconds):
    step = 180 / (wind.shape[1] - 1)
    rows, columns = np.indices(wind.shape[1:], dtype="f4")
    down, across = rows.copy(), columns.copy()
    legs = max(round(seconds / HOUR), 1)
    for _ in range(legs):
        degree_east = np.maximum(np.cos(np.radians(90 - down * step)), NARROWEST_DEGREE_EAST)
        east, north = (
            interpolated(part, down, across) * seconds / legs / METRES_PER_DEGREE / step for part in wind
        )
        down, across = np.clip(down + north, 0, len(rows) - 1), across - east / degree_east
    fine_down, fine_across = np.indices(grid.shape, dtype="f4")
    ratio = 180 / (len(grid) - 1) / step
    moved_down, moved_across = (
        interpolated(part, fine_down * ratio, fine_across * ratio) / ratio
        for part in (down - rows, across - columns)
    )
    return interpolated(grid, np.clip(fine_down + moved_down, 0, len(grid) - 1), fine_across + moved_across)


def with_as_much_as(model, grid):
    ranks_dense_near_the_highest = np.concatenate([np.linspace(0, 0.997, 400), 1 - np.logspace(-2.6, -5, 60)])
    half_band = 100
    result = np.zeros_like(grid)
    for middle in range(0, len(grid), half_band):
        band = np.s_[max(middle - half_band, 0) : middle + half_band + 1]
        have, want = (np.quantile(values[band][::2, ::2], ranks_dense_near_the_highest) for values in (grid, model))
        weight = 1 - np.abs(np.arange(len(grid))[band] - middle) / half_band
        result[band] += np.interp(grid[band], have, want) * weight[:, None].astype("f4")
    is_wet = grid > 0
    return np.where(is_wet, result, 0)
