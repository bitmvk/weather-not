"""Cuts the world's weather into small pictures for the app's map. `.github/workflows/weather.yml`
runs it a few times an hour and puts the result on GitHub Pages.

Usage: python3 tools/weather.py <folder>

It adds what is new to the folder and removes what is over, so keep the folder between two runs.

index.json lists the frames of every layer: {"made": time, "layers": {"rain": [frame, ...]}}. A
frame is {"time", "path", "level", "seen"}: when it is for (Unix seconds), its folder, its finest
level, and whether satellites saw it or it is a forecast.

A frame is a pyramid. Level L has 2^(L+1) by 2^L pieces of 450 by 450 values, 0.4 / 2^L degrees
apart, and the first value of all is at 180 degrees west, 90 north. The piece in column x and row y
is <path>/<L>-<x>-<y>.webp, grey and lossless. Wind has two sets of values, to the east and to the
north, one below the other. What a value from 0 to 255 stands for is in `SCALES`, and in
`src/map/mod.rs` for the app.
"""

import calendar
import concurrent.futures
import io
import json
import pathlib
import re
import shutil
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

import eccodes
import h5py
import numpy as np
from PIL import Image

HOUR = 3600
SIDE = 450
AHEAD = 5 * 24 * HOUR
ECMWF = "https://storage.googleapis.com/ecmwf-open-data"
RAIN = "https://noaa-enterprise-rainrate-pds.s3.amazonaws.com"
CLOUDS = "https://nowcoast.noaa.gov/geoserver/satellite/wms"

SCALES = {
    # Millimetres an hour, from 0.025 to 50. Light rain gets as much of the scale as a downpour.
    "rain": lambda mm: np.log(np.maximum(mm, 0.025) / 0.025) / np.log(50 / 0.025),
    # Watts a square metre that leave for space, matched to the satellites' pictures.
    "clouds": lambda watts: (255 - watts) / 140,
    # Celsius, from -70 to 60.
    "temperature": lambda celsius: (celsius + 70) / 130,
    # Metres a second, from -60 to 60.
    "wind": lambda speed: 0.5 + speed / 120,
}


def fetch(url, first=None, last=None):
    headers = {"User-Agent": "weather-not map job (open source)"}
    if first is not None:
        headers["Range"] = f"bytes={first}-{last}"
    for attempt in range(4):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as answer:
                return answer.read()
        except urllib.error.HTTPError as error:
            if error.code in (403, 404) or attempt == 3:
                raise
        except OSError:
            if attempt == 3:
                raise
        time.sleep(2**attempt)


def stamp(seconds, form):
    return time.strftime(form, time.gmtime(seconds))


def level_of(values, west, north, step, level):
    """A grid around the world, laid out as a level: the average around each of its points."""
    cell = 0.4 / 2**level
    across, down = 2 * SIDE * 2**level, SIDE * 2**level
    # A point stands for the ground around it, so the first one reaches back over the date line.
    room = int(np.ceil(cell / step)) + 1
    padded = np.pad(np.pad(values, ((0, 0), (room, room)), mode="wrap"), ((room, room), (0, 0)), mode="edge")
    left = (-180 - cell / 2 - (west - step / 2)) / step + room
    top = ((north + step / 2) - (90 + cell / 2)) / step + room
    box = (left, top, left + across * cell / step, top + down * cell / step)
    # Finer than the grid, values blend; coarser, they are averaged.
    way = Image.Resampling.BOX if cell >= step * 0.99 else Image.Resampling.BILINEAR
    return np.asarray(Image.fromarray(padded.astype("f4")).resize((across, down), way, box))


def write(folder, layer, grids, west, north, step, deepest):
    """Writes the pyramid of a frame. It shows up under its name only when it is complete."""
    part = folder.with_name(folder.name + ".part")
    shutil.rmtree(part, ignore_errors=True)
    part.mkdir(parents=True)
    for level in range(deepest + 1):
        planes = [level_of(grid, west, north, step, level) for grid in grids]
        planes = [(np.clip(SCALES[layer](plane), 0, 1) * 255).round().astype("u1") for plane in planes]
        for y in range(2**level):
            for x in range(2 ** (level + 1)):
                cut = np.s_[y * SIDE : (y + 1) * SIDE, x * SIDE : (x + 1) * SIDE]
                piece = Image.fromarray(np.vstack([plane[cut] for plane in planes]))
                piece.convert("RGB").save(part / f"{level}-{x}-{y}.webp", lossless=True, quality=50, method=3)
    shutil.rmtree(folder, ignore_errors=True)
    part.rename(folder)


# The forecast


def values(message):
    """A GRIB message from ECMWF: a value every 0.1 degrees, from 180 west and 90 north."""
    handle = eccodes.codes_new_from_message(message)
    try:
        read = lambda key: eccodes.codes_get(handle, key)
        shape = read("Nj"), read("Ni")
        corner = read("latitudeOfFirstGridPointInDegrees"), read("longitudeOfFirstGridPointInDegrees") % 360
        if shape != (1801, 3600) or corner != (90, 180):
            raise ValueError(f"the forecast has a new shape: {shape} from {corner}")
        return eccodes.codes_get_values(handle).reshape(shape)
    finally:
        eccodes.codes_release(handle)


def step_url(run, hours):
    return f"{ECMWF}/{stamp(run, '%Y%m%d/%Hz')}/ifs/0p1/oper/{stamp(run, '%Y%m%d%H')}0000-{hours}h-oper-fc-sfc"


def newest_run(now, hours):
    """The newest forecast that is out up to the last hour needed."""
    latest = now // (6 * HOUR) * 6 * HOUR
    for run in range(latest, latest - 48 * HOUR, -6 * HOUR):
        try:
            fetch(step_url(run, hours(run)[-1]) + ".index")
            return run
        except urllib.error.HTTPError:
            pass
    raise RuntimeError("no forecast in two days")


def forecast_step(root, run, hours):
    """Writes the frames of all layers for one step of a forecast. Runs in a process of its own."""
    path = lambda layer: root / layer / f"{stamp(run, '%Y%m%d%H')}-{hours:03}"
    if all(path(layer).exists() for layer in SCALES):
        return

    def read(hours, *names):
        url = step_url(run, hours)
        found = {}
        for line in fetch(url + ".index").splitlines():
            entry = json.loads(line)
            if entry["param"] in names and entry["levtype"] == "sfc":
                found[entry["param"]] = entry["_offset"], entry["_offset"] + entry["_length"] - 1
        return [values(fetch(url + ".grib2", *found[name])) for name in names]

    rain, kelvin, east, north, heat = read(hours, "tprate", "2t", "10u", "10v", "ttr")
    # The heat that has left for space is a sum since the start.
    before = read(hours - 3, "ttr")[0] if hours > 3 else 0
    grids = {
        "rain": [rain * 3600],
        "clouds": [(before - heat) / (3 * HOUR)],
        "temperature": [kelvin - 273.15],
        "wind": [east, north],
    }
    for layer, grid in grids.items():
        write(path(layer), layer, grid, -180, 90, 0.1, FORECAST_LEVEL[layer])


# Wind and clouds have few details.
FORECAST_LEVEL = {"rain": 2, "clouds": 1, "temperature": 2, "wind": 1}


def forecast(root, now, pool):
    first = now // (3 * HOUR) * 3 * HOUR
    wanted = range(first, first + AHEAD + 1, 3 * HOUR)
    hours = lambda run: [h for t in wanted if (h := (t - run) // HOUR) >= 3]
    run = newest_run(now, hours)
    print("forecast of", stamp(run, "%Y-%m-%d %H:%M"))
    jobs = [pool.submit(forecast_step, root, run, h) for h in hours(run)]
    for job in jobs:
        job.result()
    for h in hours(run):
        for layer, level in FORECAST_LEVEL.items():
            path = f"{layer}/{stamp(run, '%Y%m%d%H')}-{h:03}"
            yield layer, {"time": run + h * HOUR, "path": path, "level": level, "seen": False}


# What satellites have seen

RAIN_LEVEL, CLOUDS_LEVEL = 4, 2


def rain_files(now):
    """The files of the last three hours, by time. Each time comes again with every satellite that
    is added, and the fifth is the last."""
    found = {}
    for hour in range(now // HOUR - 3, now // HOUR + 1):
        prefix = f"BLEND/RainRate-Blend-INST/{stamp(hour * HOUR, '%Y/%m/%d/%H')}/"
        page = fetch(f"{RAIN}/?list-type=2&prefix={urllib.parse.quote(prefix)}").decode()
        for key, count, start in re.findall(r"<Key>([^<]*GLB-(\d)_[^<]*_s(\d{12})\d*_[^<]*)</Key>", page):
            seconds = calendar.timegm(time.strptime(start, "%Y%m%d%H%M"))
            found[seconds] = max(found.get(seconds, (0, "")), (int(count), key))
    # When a satellite is missing, what there is has to do after a while.
    return {t: key for t, (count, key) in found.items() if t > now - 3 * HOUR and (count == 5 or t < now - HOUR)}


def rain_frame(path, key):
    if path.exists():
        return
    with h5py.File(io.BytesIO(fetch(f"{RAIN}/{key}"))) as file:
        corner = [round(float(file.attrs[f"geospatial_{name}"][0]), 2) for name in ("lat_max", "lon_min")]
        rate = file["RRQPE"]
        if rate.shape != (6501, 18000) or corner != [70, -180]:
            raise ValueError(f"the satellite rain has a new shape: {rate.shape} from {corner}")
        # Nothing where no satellite looks. The rest is in tenths of a millimetre.
        seen = np.maximum(rate[:], 0).astype("f4") * 0.1
    # Satellites see the edges badly, so rain fades there and does not end in a straight line.
    latitude = 70 - 0.02 * np.arange(len(seen))
    seen *= np.clip(np.minimum(70 - latitude, latitude + 60) / 3, 0, 1)[:, None]
    # Up to the poles, so that it covers the world like everything else.
    whole = np.pad(seen, ((1000, 1500), (0, 0)))
    write(path, "rain", [whole], -180, 90, 0.02, RAIN_LEVEL)


def clouds_frame(path, seconds):
    if path.exists():
        return
    when = stamp(seconds, "%Y-%m-%dT%H:%M:%S.000Z")
    picture = fetch(
        f"{CLOUDS}?service=WMS&version=1.1.1&request=GetMap&layers=global_longwave_imagery_mosaic&styles="
        f"&srs=EPSG:4326&bbox=-180,-90,180,90&width=3600&height=1800&format=image/jpeg&time={when}"
    )
    # For a time it does not have, the server answers with a note, which is no picture.
    grey = np.asarray(Image.open(io.BytesIO(picture)).convert("L")).astype("f4")
    # Pure white is where no satellite looks, near the poles. Warm ground is dark, and low clouds
    # are hardly lighter.
    cover = np.where(grey >= 250, 0, np.clip((grey - 96) / 114, 0, 1))
    write(path, "clouds", [255 - 140 * cover], -179.95, 89.95, 0.1, CLOUDS_LEVEL)


def seen(root, now, pool):
    jobs = []
    for seconds, key in sorted(rain_files(now).items()):
        path = f"rain/seen-{stamp(seconds, '%Y%m%d%H%M')}"
        frame = {"time": seconds, "path": path, "level": RAIN_LEVEL, "seen": True}
        jobs.append(("rain", frame, pool.submit(rain_frame, root / path, key)))
    for seconds in range(now // HOUR * HOUR - 6 * HOUR, now, HOUR):
        path = f"clouds/seen-{stamp(seconds, '%Y%m%d%H%M')}"
        frame = {"time": seconds, "path": path, "level": CLOUDS_LEVEL, "seen": True}
        jobs.append(("clouds", frame, pool.submit(clouds_frame, root / path, seconds)))
    for layer, frame, job in jobs:
        try:
            job.result()
            yield layer, frame
        except Exception as error:
            # The newest are often not out yet, and the map does without one that is broken.
            print("without", frame["path"], repr(error)[:200])


def main():
    root = pathlib.Path(sys.argv[1])
    root.mkdir(parents=True, exist_ok=True)
    now = int(time.time())
    layers = {layer: [] for layer in SCALES}
    with concurrent.futures.ProcessPoolExecutor() as pool:
        for layer, frame in [*seen(root, now, pool), *forecast(root, now, pool)]:
            layers[layer].append(frame)
    for layer, frames in layers.items():
        frames.sort(key=lambda frame: frame["time"])
        keep = {frame["path"] for frame in frames}
        for path in (root / layer).iterdir():
            if f"{layer}/{path.name}" not in keep:
                shutil.rmtree(path)
        print(layer, len(frames), "frames,", sum(frame["seen"] for frame in frames), "seen")
    (root / "index.json").write_text(json.dumps({"made": now, "layers": layers}, separators=(",", ":")))


if __name__ == "__main__":
    main()
