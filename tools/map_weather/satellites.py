import calendar
import io
import time

import h5py
import numpy as np
from PIL import Image, ImageFilter

from . import ecmwf
from .clock import BEHIND, FORECAST_STEPS_EVERY, HOUR, rounded_down, stamp
from .download import NotPublished, fetch, find_keys
from .pyramid import Grid, frame, write

RAIN = "https://noaa-enterprise-rainrate-pds.s3.amazonaws.com"
CLOUDS = "https://noaa-gmgsi-pds.s3.amazonaws.com"

ALL_RAIN_SATELLITES = 5
WAIT_FOR_ALL_SATELLITES = HOUR
EVERY_RAIN_PICTURE_FOR = 3 * HOUR
FINE_CLOUDS_FOR = 6 * HOUR

RAIN_SHAPE = (6501, 18000)
RAIN_STEP_DEGREES = 0.02
RAIN_NORTH, RAIN_SOUTH = 70, -60
RAIN_FADES_AT_EDGE_OVER_DEGREES = 3
ROWS_TO_NORTH_POLE, ROWS_TO_SOUTH_POLE = 1000, 1500
MM_PER_RAIN_UNIT = 0.1

CLOUDS_SHAPE = (3000, 4999)
WARM_GROUND_GREY = 96
GREYS_FROM_GROUND_TO_HIGHEST_CLOUDS = 114
GREYS_WITH_A_PICTURE = (8, 250)
CLOUDS_END_AT_LATITUDE = 66
CLOUDS_FADE_OVER_DEGREES = 12
SEAM_BLUR_PIXELS = 20


def rain_folder(seconds):
    return f"BLEND/RainRate-Blend-INST/{stamp(seconds, '%Y/%m/%d/%H')}/"


def newest_key(bucket, prefix, pattern="[^<]*"):
    keys = find_keys(bucket, prefix, f"({pattern})")
    if not keys:
        raise NotPublished(f"{bucket}/{prefix}")
    return max(keys)


def recent_rain_keys(now):
    most_satellites = {}
    for hour in range(now // HOUR - EVERY_RAIN_PICTURE_FOR // HOUR, now // HOUR + 1):
        found = find_keys(RAIN, rain_folder(hour * HOUR), r"([^<]*GLB-(\d)_[^<]*_s(\d{12})\d*_[^<]*)")
        for key, satellites, start in found:
            seconds = calendar.timegm(time.strptime(start, "%Y%m%d%H%M"))
            most_satellites[seconds] = max(most_satellites.get(seconds, (0, "")), (int(satellites), key))
    return {
        t: key
        for t, (satellites, key) in most_satellites.items()
        if t > now - EVERY_RAIN_PICTURE_FOR
        and (satellites == ALL_RAIN_SATELLITES or t < now - WAIT_FOR_ALL_SATELLITES)
    }


def write_rain(path, level, seconds, key=None):
    if path.exists():
        return
    key = key or newest_key(RAIN, rain_folder(seconds), rf"[^<]*_s{stamp(seconds, '%Y%m%d%H%M')}[^<]*")
    with h5py.File(io.BytesIO(fetch(f"{RAIN}/{key}"))) as file:
        corner = [round(float(file.attrs[f"geospatial_{name}"][0]), 2) for name in ("lat_max", "lon_min")]
        rate = file["RRQPE"]
        if rate.shape != RAIN_SHAPE or corner != [RAIN_NORTH, -180]:
            raise ValueError(f"the satellite rain has a new shape: {rate.shape} from {corner}")
        seen = np.maximum(rate[:], 0).astype("f4") * MM_PER_RAIN_UNIT
    latitude = RAIN_NORTH - RAIN_STEP_DEGREES * np.arange(len(seen))
    degrees_from_edge = np.minimum(RAIN_NORTH - latitude, latitude - RAIN_SOUTH)
    seen *= np.clip(degrees_from_edge / RAIN_FADES_AT_EDGE_OVER_DEGREES, 0, 1)[:, None]
    from_pole_to_pole = np.pad(seen, ((ROWS_TO_NORTH_POLE, ROWS_TO_SOUTH_POLE), (0, 0)))
    write(path, "rain", Grid([from_pole_to_pole], RAIN_STEP_DEGREES), level)


def in_even_rows(grey, row_latitudes, latitudes):
    row = np.interp(-latitudes, -row_latitudes, np.arange(len(row_latitudes)))
    above = np.minimum(row.astype(int), len(row_latitudes) - 2)
    part = (row - above)[:, None]
    return grey[above] * (1 - part) + grey[above + 1] * part


def trust_in_picture(grey, latitudes):
    nothing_sent, blank = GREYS_WITH_A_PICTURE
    has_picture = Image.fromarray(((grey > nothing_sent) & (grey < blank)).astype("u1") * 255)
    blurred = np.asarray(
        has_picture.filter(ImageFilter.MinFilter(9)).filter(ImageFilter.GaussianBlur(SEAM_BLUR_PIXELS))
    )
    seen_from_above = np.clip((CLOUDS_END_AT_LATITUDE - np.abs(latitudes)) / CLOUDS_FADE_OVER_DEGREES, 0, 1)
    return np.clip(blurred / 127.5 - 1, 0, 1) * seen_from_above[:, None]


def write_clouds(path, level, seconds, run, kept):
    if path.exists():
        return
    key = newest_key(CLOUDS, f"GMGSI_LW/{stamp(seconds, '%Y/%m/%d/%H')}/")
    with h5py.File(io.BytesIO(fetch(f"{CLOUDS}/{key}"))) as file:
        grey, north, east = file["data"][0], file["lat"][:, 0].astype("f8"), file["lon"][0]
    is_off_date_line = abs(abs(east[0]) - 180) > 0.1
    if grey.shape != CLOUDS_SHAPE or is_off_date_line or np.any(np.diff(north) >= 0):
        raise ValueError(f"the satellite clouds have a new shape: {grey.shape} from {north[0]}, {east[0]}")
    across, down = len(east), len(east) // 2
    step = 360 / across
    latitudes = 90 - step * (np.arange(down) + 0.5)
    grey = in_even_rows(grey, north, latitudes)
    seen = np.clip((grey - WARM_GROUND_GREY) / GREYS_FROM_GROUND_TO_HIGHEST_CLOUDS, 0, 1)
    trust = trust_in_picture(grey, latitudes)
    end_of_step = rounded_down(seconds - run, FORECAST_STEPS_EVERY) + FORECAST_STEPS_EVERY
    forecast = np.clip(ecmwf.clouds_of_three_hours_until(kept, run, end_of_step // HOUR), 0, 1).astype("f4")
    without_half_rows_at_poles = (0, 0.5, 3600, 1800.5)
    forecast = np.asarray(
        Image.fromarray(forecast).resize((across, down), Image.Resampling.BILINEAR, without_half_rows_at_poles)
    )
    write(path, "clouds", Grid([seen * trust + forecast * (1 - trust)], step, north=latitudes[0]), level)


def jobs(now, newest_forecast, pool, root, kept):
    this_hour = rounded_down(now, HOUR)
    fine_clouds_from = this_hour - FINE_CLOUDS_FOR
    rain = [
        *((t, f"rain/seen-{stamp(t, '%Y%m%d%H%M')}", 4, key) for t, key in recent_rain_keys(now).items()),
        *(
            (t, f"rain/past-{stamp(t, '%Y%m%d%H')}", 3, None)
            for t in range(this_hour - BEHIND, now - EVERY_RAIN_PICTURE_FOR, HOUR)
        ),
    ]
    clouds = [
        *((t, f"clouds/recent-{stamp(t, '%Y%m%d%H')}", 2) for t in range(fine_clouds_from, now, HOUR)),
        *(
            (t, f"clouds/before-{stamp(t, '%Y%m%d%H')}", 1)
            for t in range(this_hour - BEHIND, fine_clouds_from, HOUR)
        ),
    ]
    for t, path, level, key in rain:
        yield [("rain", frame(t, path, level, "noaa", seen=True))], pool.submit(write_rain, root / path, level, t, key)
    for t, path, level in clouds:
        run = ecmwf.best_settled_run(newest_forecast, t)
        job = pool.submit(write_clouds, root / path, level, t, run, kept)
        yield [("clouds", frame(t, path, level, "noaa", seen=True))], job
