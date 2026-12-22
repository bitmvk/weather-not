"""Cuts the world's weather into small pictures for the app's map. `.github/workflows/weather.yml`
runs it a few times an hour and puts the result on GitHub Pages.

Usage: python3 tools/weather.py <folder>

It adds what is new to the folder and removes what is over, so keep the folder between two runs.

index.json lists the frames of every layer: {"made": time, "layers": {"rain": [frame, ...]}}. A
frame is {"time", "path", "level", "seen"}: when it is for (Unix seconds), its folder, its finest
level, and whether satellites saw it or it is a forecast. They go from a week ago to five days
ahead, and the older ones have less detail.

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
from PIL import Image, ImageFilter

HOUR = 3600
SIDE = 450
AHEAD = 5 * 24 * HOUR
BEHIND = 7 * 24 * HOUR
ECMWF = "https://storage.googleapis.com/ecmwf-open-data"
RAIN = "https://noaa-enterprise-rainrate-pds.s3.amazonaws.com"
CLOUDS = "https://noaa-gmgsi-pds.s3.amazonaws.com"

SCALES = {
    # Millimetres an hour, from 0.025 to 50. Light rain gets as much of the scale as a downpour.
    "rain": lambda mm: np.log(np.maximum(mm, 0.025) / 0.025) / np.log(50 / 0.025),
    # How bright a cloud is in infrared.
    "clouds": lambda part: part,
    # Celsius, from -70 to 60.
    "temperature": lambda celsius: (celsius + 70) / 130,
    # Metres a second, from -60 to 60.
    "wind": lambda speed: 0.5 + speed / 120,
}
# How many steps of the scale are told apart. Fewer make smaller files, and a colour does not show
# more. Temperature and wind are also read as numbers.
STEPS = {"rain": 63, "clouds": 63, "temperature": 255, "wind": 255}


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
        steps = STEPS[layer]
        parts = [(np.clip(SCALES[layer](plane), 0, 1) * steps).round() / steps for plane in planes]
        planes = [(part * 255).round().astype("u1") for part in parts]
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


def read(run, hours, *names):
    """Fields of one step of a forecast."""
    url = step_url(run, hours)
    found = {}
    for line in fetch(url + ".index").splitlines():
        entry = json.loads(line)
        if entry["param"] in names and entry["levtype"] == "sfc":
            found[entry["param"]] = entry["_offset"], entry["_offset"] + entry["_length"] - 1
    return [values(fetch(url + ".grib2", *found[name])) for name in names]


def forecast_clouds(run, hours):
    """Clouds in the three hours up to a step, on the scale of the satellites' pictures."""
    # The heat that leaves for space, which is what satellites see clouds by. It is a sum since the
    # start.
    heat, before = read(run, hours, "ttr")[0], read(run, hours - 3, "ttr")[0] if hours > 3 else 0
    return (255 - (before - heat) / (3 * HOUR)) / 140


def forecast_step(root, run, hours, paths):
    """Writes the frames of one step of a forecast: a path and its finest level for every layer
    wanted. Runs in a process of its own."""
    paths = {layer: (root / path, level) for layer, (path, level) in paths.items() if not (root / path).exists()}

    grids = {
        "rain": lambda: [read(run, hours, "tprate")[0] * 3600],
        "clouds": lambda: [forecast_clouds(run, hours)],
        "temperature": lambda: [read(run, hours, "2t")[0] - 273.15],
        "wind": lambda: read(run, hours, "10u", "10v"),
    }
    for layer, (path, level) in paths.items():
        write(path, layer, grids[layer](), -180, 90, 0.1, level)


# Wind and clouds have few details.
FORECAST_LEVEL = {"rain": 2, "clouds": 1, "temperature": 2, "wind": 1}


def run_for(newest, t):
    """The forecast that is best for a time, which leaves it a few hours to settle first."""
    return min(newest, (t - 3 * HOUR) // (6 * HOUR) * 6 * HOUR)


def forecast(now, newest, pool, root):
    """From the week that is over, as the forecasts of then had it, to the days ahead."""
    this = now // (3 * HOUR) * 3 * HOUR
    for t in range(this - BEHIND, this + AHEAD + 1, 3 * HOUR):
        run = run_for(newest, t)
        hours = (t - run) // HOUR
        name = f"{stamp(run, '%Y%m%d%H')}-{hours:03}"
        if t < this:
            # Satellites saw the rain and the clouds.
            paths = {layer: (f"{layer}/past-{name}", 1) for layer in ("temperature", "wind")}
        else:
            paths = {layer: (f"{layer}/{name}", level) for layer, level in FORECAST_LEVEL.items()}
        frames = [
            (layer, {"time": t, "path": path, "level": level, "seen": False}) for layer, (path, level) in paths.items()
        ]
        yield frames, pool.submit(forecast_step, root, run, hours, paths)


# What satellites have seen


def newest_file(server, prefix, pattern="[^<]*"):
    """The last file with this beginning, or none."""
    page = fetch(f"{server}/?list-type=2&prefix={urllib.parse.quote(prefix)}").decode()
    return max(re.findall(rf"<Key>({pattern})</Key>", page), default=None)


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


def rain_frame(path, level, seconds, key=None):
    if path.exists():
        return
    folder = f"BLEND/RainRate-Blend-INST/{stamp(seconds, '%Y/%m/%d/%H')}/"
    key = key or newest_file(RAIN, folder, rf"[^<]*_s{stamp(seconds, '%Y%m%d%H%M')}[^<]*")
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
    write(path, "rain", [whole], -180, 90, 0.02, level)


def clouds_frame(path, level, seconds, run):
    """What satellites saw, and past their edge, where nothing sees the poles, the forecast of then."""
    if path.exists():
        return
    key = newest_file(CLOUDS, f"GMGSI_LW/{stamp(seconds, '%Y/%m/%d/%H')}/")
    with h5py.File(io.BytesIO(fetch(f"{CLOUDS}/{key}"))) as file:
        grey, north, east = file["data"][0], file["lat"][:, 0].astype("f8"), file["lon"][0]
    count = len(east)
    # The columns start at the date line, whichever side of it that rounds to.
    if grey.shape != (3000, 4999) or abs(abs(east[0]) - 180) > 0.1 or np.any(np.diff(north) >= 0):
        raise ValueError(f"the satellite clouds have a new shape: {grey.shape} from {north[0]}, {east[0]}")
    # Rows lie closer together towards the poles. This lays them out evenly.
    step = 360 / count
    latitude = 90 - step * (np.arange(count // 2) + 0.5)
    row = np.interp(-latitude, -north, np.arange(len(north)))
    above = np.minimum(row.astype(int), len(north) - 2)
    part = (row - above)[:, None]
    grey = grey[above] * (1 - part) + grey[above + 1] * part
    # Warm ground is dark, and low clouds are hardly lighter.
    seen = np.clip((grey - 96) / 114, 0, 1)
    # White is where a satellite sent nothing, and towards the edge they see clouds from the side.
    # The seam has to be wide enough not to show.
    here = Image.fromarray(((grey > 8) & (grey < 250)).astype("u1") * 255)
    here = np.asarray(here.filter(ImageFilter.MinFilter(9)).filter(ImageFilter.GaussianBlur(20)))
    trust = np.clip(here / 127.5 - 1, 0, 1) * np.clip((66 - np.abs(latitude)) / 12, 0, 1)[:, None]
    # The three hours of the forecast that the time falls in.
    hours = (seconds - run) // (3 * HOUR) * 3 + 3
    other = np.clip(forecast_clouds(run, hours), 0, 1).astype("f4")
    other = np.asarray(Image.fromarray(other).resize((count, count // 2), Image.Resampling.BILINEAR, (0, 0.5, 3600, 1800.5)))
    write(path, "clouds", [seen * trust + other * (1 - trust)], -180, latitude[0], step, level)


def seen(now, newest, pool, root):
    this = now // HOUR * HOUR
    recent = rain_files(now)
    rain = [(t, f"rain/seen-{stamp(t, '%Y%m%d%H%M')}", 4, key) for t, key in recent.items()]
    clouds = [(t, f"clouds/recent-{stamp(t, '%Y%m%d%H')}", 2) for t in range(this - 6 * HOUR, now, HOUR)]
    rain += [(t, f"rain/past-{stamp(t, '%Y%m%d%H')}", 3, None) for t in range(this - BEHIND, now - 3 * HOUR, HOUR)]
    clouds += [(t, f"clouds/before-{stamp(t, '%Y%m%d%H')}", 1) for t in range(this - BEHIND, this - 6 * HOUR, HOUR)]
    for t, path, level, key in rain:
        frame = {"time": t, "path": path, "level": level, "seen": True}
        yield [("rain", frame)], pool.submit(rain_frame, root / path, level, t, key)
    for t, path, level in clouds:
        frame = {"time": t, "path": path, "level": level, "seen": True}
        yield [("clouds", frame)], pool.submit(clouds_frame, root / path, level, t, run_for(newest, t))


def main():
    root = pathlib.Path(sys.argv[1])
    root.mkdir(parents=True, exist_ok=True)
    now = int(time.time())
    layers = {layer: [] for layer in SCALES}
    newest = newest_run(now, lambda run: [(now // (3 * HOUR) * 3 * HOUR + AHEAD - run) // HOUR])
    print("forecast of", stamp(newest, "%Y-%m-%d %H:%M"))
    with concurrent.futures.ProcessPoolExecutor() as pool:
        for frames, job in [*seen(now, newest, pool, root), *forecast(now, newest, pool, root)]:
            try:
                job.result()
            except Exception as error:
                # The newest are often not out yet, and the map does without one that is broken.
                print("without", frames[0][1]["path"], repr(error)[:200])
                continue
            for layer, frame in frames:
                layers[layer].append(frame)
    ahead = [len([frame for frame in frames if frame["time"] > now]) for frames in layers.values()]
    if min(ahead) < 30:
        raise RuntimeError(f"too little of the forecast to publish: {ahead}")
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
