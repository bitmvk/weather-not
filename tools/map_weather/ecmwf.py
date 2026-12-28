import json

import numpy as np

from .clock import DAY, FORECAST_RUNS_EVERY, FORECAST_STEPS_EVERY, HOUR, rounded_down, runs_back_from, stamp
from .download import fetch, first_published
from .grib import values_from_date_line_and_north_pole

SERVER = "https://storage.googleapis.com/ecmwf-open-data"
SURFACE_STEP_DEGREES = 0.1
SURFACE_SHAPE = (1801, 3600)
HIGH_WIND_SHAPE = (721, 1440)
LAST_HOUR_WITH_GUSTS_AS_10FG = 90
HOURS_FOR_A_RUN_TO_SETTLE = 3


def forecast_url(run, hours, grid, kind):
    folder = f"{SERVER}/{stamp(run, '%Y%m%d/%Hz')}/ifs/{grid}/oper"
    return f"{folder}/{stamp(run, '%Y%m%d%H')}0000-{hours}h-oper-{kind}"


def newest_run(now, last_time_needed):
    def ask(run):
        fetch(forecast_url(run, (last_time_needed - run) // HOUR, "0p1", "fc-sfc") + ".index")

    published = first_published(runs_back_from(now, 2 * DAY), ask)
    if not published:
        raise RuntimeError("no forecast in two days")
    return published[0]


def best_settled_run(newest, t):
    return min(newest, rounded_down(t - HOURS_FOR_A_RUN_TO_SETTLE * HOUR, FORECAST_RUNS_EVERY))


def read_fields(kept, url, names, shape, **wanted):
    byte_ranges = {}
    for line in kept.fetch(url + ".index").splitlines():
        entry = json.loads(line)
        if entry["param"] in names and all(entry.get(key) == value for key, value in wanted.items()):
            byte_ranges[entry["param"]] = entry["_offset"], entry["_offset"] + entry["_length"] - 1
    return [
        values_from_date_line_and_north_pole(kept.fetch(url + ".grib2", *byte_ranges[name]), shape) for name in names
    ]


def surface(kept, run, hours, *names):
    return read_fields(kept, forecast_url(run, hours, "0p1", "fc-sfc"), names, SURFACE_SHAPE, levtype="sfc")


def high_wind_east_and_north(kept, run, hours, hectopascals):
    url = forecast_url(run, hours, "0p25", "fc")
    parts = read_fields(kept, url, ("u", "v"), HIGH_WIND_SHAPE, levtype="pl", levelist=str(hectopascals))
    return np.stack(parts).astype("f4")


def clouds_as_satellites_see_heat(watts):
    return (255 - watts) / 140


def rain_mm_per_hour(kept, run, hours):
    return surface(kept, run, hours, "tprate")[0] * 3600


def clouds_of_three_hours_until(kept, run, hours):
    joules = surface(kept, run, hours, "ttr")[0]
    joules_before = surface(kept, run, hours - 3, "ttr")[0] if hours > 3 else 0
    return clouds_as_satellites_see_heat((joules_before - joules) / FORECAST_STEPS_EVERY)


def vapour_pressure_by_magnus_with_alduchov_and_eskridge(kelvin):
    return np.exp(17.625 * (kelvin - 273.15) / (kelvin - 30.11))


def relative_humidity(kept, run, hours):
    air, dew_point = surface(kept, run, hours, "2t", "2d")
    pressure = vapour_pressure_by_magnus_with_alduchov_and_eskridge
    return pressure(dew_point) / pressure(air)


def strongest_gusts_of_three_hours_until(kept, run, hours):
    return surface(kept, run, hours, "10fg" if hours <= LAST_HOUR_WITH_GUSTS_AS_10FG else "10fg3")


PLANES = {
    "rain": lambda kept, run, hours: [rain_mm_per_hour(kept, run, hours)],
    "clouds": lambda kept, run, hours: [clouds_of_three_hours_until(kept, run, hours)],
    "temperature": lambda kept, run, hours: [surface(kept, run, hours, "2t")[0] - 273.15],
    "wind": lambda kept, run, hours: surface(kept, run, hours, "10u", "10v"),
    "gusts": strongest_gusts_of_three_hours_until,
    "humidity": lambda kept, run, hours: [relative_humidity(kept, run, hours)],
}
