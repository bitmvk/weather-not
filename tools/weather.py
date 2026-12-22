"""Cuts the world's weather into small pictures for the app's map. `.github/workflows/weather.yml`
runs it a few times an hour and puts the result on GitHub Pages.

Usage: python3 tools/weather.py <folder>

It adds what is new to the folder and removes what is over, so keep the folder between two runs.

index.json lists the frames of every layer, and the tropical storms:
{"made": time, "layers": {"rain": [frame, ...]}, "more": {"gusts": [frame, ...]},
"storms": [storm, ...]}. Apps up to alpha 20 cannot read a list with a layer they do not know, so new
layers go into "more". A frame is {"time", "path", "level", "seen", "by"}: when it is for (Unix seconds), its folder, its finest level, whether
satellites saw it or it is a forecast, and whose it is: "noaa", "ecmwf", "dwd", or "both" for a mix
of the two forecasts. They go from a week ago to five days ahead, and the older ones have less
detail. Storms are described at `storms`.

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
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

import eccodes
import h5py
import numpy as np
from PIL import Image, ImageFilter
from scipy.spatial import cKDTree

HOUR = 3600
SIDE = 450
AHEAD = 5 * 24 * HOUR
BEHIND = 7 * 24 * HOUR
ECMWF = "https://storage.googleapis.com/ecmwf-open-data"
DWD = "https://opendata.dwd.de/weather/nwp/v1/m/icon/p"
RAIN = "https://noaa-enterprise-rainrate-pds.s3.amazonaws.com"
CLOUDS = "https://noaa-gmgsi-pds.s3.amazonaws.com"
STORMS = "https://noaa-gfs-bdp-pds.s3.amazonaws.com"

SCALES = {
    # Millimetres an hour, from 0.025 to 50. Light rain gets as much of the scale as a downpour.
    "rain": lambda mm: np.log(np.maximum(mm, 0.025) / 0.025) / np.log(50 / 0.025),
    # How bright a cloud is in infrared.
    "clouds": lambda part: part,
    # Celsius, from -70 to 60.
    "temperature": lambda celsius: (celsius + 70) / 130,
    # Metres a second, from -60 to 60.
    "wind": lambda speed: 0.5 + speed / 120,
    # Metres a second, from 0 to 60.
    "gusts": lambda speed: speed / 60,
    # Relative, from 0 to 1.
    "humidity": lambda part: part,
}
# How many steps of the scale are told apart. Fewer make smaller files, and a colour does not show
# more. Temperature and wind are also read as numbers.
STEPS = {"rain": 63, "clouds": 63, "temperature": 255, "wind": 255, "gusts": 127, "humidity": 50}
# What came after alpha 20.
MORE = {"humidity", "gusts"}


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


# The forecast of ECMWF, every three hours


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


def clouds_by_heat(watts):
    """Clouds on the scale of the satellites' pictures, from the heat that leaves for space. That is
    what satellites see them by."""
    return (255 - watts) / 140


def forecast_rain(run, hours):
    return read(run, hours, "tprate")[0] * 3600


def forecast_clouds(run, hours):
    """Clouds in the three hours up to a step."""
    # The heat is a sum since the start.
    heat, before = read(run, hours, "ttr")[0], read(run, hours - 3, "ttr")[0] if hours > 3 else 0
    return clouds_by_heat((before - heat) / (3 * HOUR))


def forecast_humidity(run, hours):
    """How much of the water that the air can hold is in it, by its temperature and its dew point."""
    # Magnus' formula, with the numbers of Alduchov and Eskridge.
    holds = lambda kelvin: np.exp(17.625 * (kelvin - 273.15) / (kelvin - 30.11))
    air, dew = read(run, hours, "2t", "2d")
    return holds(dew) / holds(air)


def forecast_step(root, run, hours, paths):
    """Writes the frames of one step of a forecast: a path and its finest level for every layer
    wanted. Runs in a process of its own."""
    paths = {layer: (root / path, level) for layer, (path, level) in paths.items() if not (root / path).exists()}

    grids = {
        "rain": lambda: [forecast_rain(run, hours)],
        "clouds": lambda: [forecast_clouds(run, hours)],
        "temperature": lambda: [read(run, hours, "2t")[0] - 273.15],
        "wind": lambda: read(run, hours, "10u", "10v"),
        # The strongest of the three hours before, which has another name after 90 hours.
        "gusts": lambda: read(run, hours, "10fg" if hours <= 90 else "10fg3"),
        "humidity": lambda: [forecast_humidity(run, hours)],
    }
    for layer, (path, level) in paths.items():
        write(path, layer, grids[layer](), -180, 90, 0.1, level)


# Rain and temperature have more details than the others.
FORECAST_LEVEL = {"rain": 2, "clouds": 1, "temperature": 2, "wind": 1, "gusts": 1, "humidity": 1}
# What satellites do not see, and ICON is not used for.
UNSEEN = ("temperature", "wind", "gusts", "humidity")


def run_for(newest, t):
    """The forecast that is best for a time, which leaves it a few hours to settle first."""
    return min(newest, (t - 3 * HOUR) // (6 * HOUR) * 6 * HOUR)


def forecast(now, newest, icon, pool, root):
    """From the week that is over, as the forecasts of then had it, to the days ahead. ICON has the
    rain and the clouds as far as it goes, if there is one."""
    this = now // (3 * HOUR) * 3 * HOUR
    for t in range(this - BEHIND, this + AHEAD + 1, 3 * HOUR):
        run = run_for(newest, t)
        hours = (t - run) // HOUR
        name = f"{stamp(run, '%Y%m%d%H')}-{hours:03}"
        if t < this:
            # Satellites saw the rain and the clouds.
            paths = {layer: (f"{layer}/past-{name}", 1) for layer in UNSEEN}
        else:
            layers = UNSEEN if icon and t <= icon.run + icon.JOINED * HOUR else FORECAST_LEVEL
            paths = {layer: (f"{layer}/{name}", FORECAST_LEVEL[layer]) for layer in layers}
        frames = [
            (layer, {"time": t, "path": path, "level": level, "seen": False, "by": "ecmwf"})
            for layer, (path, level) in paths.items()
        ]
        yield frames, pool.submit(forecast_step, root, run, hours, paths)


# ICON, the forecast of the German weather service: every hour, and hours before ECMWF's is out


class Icon:
    """A run of ICON. Its values lie in triangles, and `near` and `weights` say which three of them
    are closest to each point of a grid like ECMWF's."""

    # It goes on for longer than it comes every hour. Over those last steps it gives way to ECMWF,
    # so that the weather does not jump where they meet.
    HOURLY = 78
    JOINED = 90

    def __init__(self, run, folder):
        self.run, self.folder = run, pathlib.Path(folder)
        around = lambda lat, lon: np.stack(
            [np.cos(lat) * np.cos(lon), np.cos(lat) * np.sin(lon), np.sin(lat)], axis=-1
        ).astype("f4")
        triangles = cKDTree(around(*(np.radians(self.field(name, 0)) for name in ("CLAT", "CLON"))))
        rows, columns = np.radians(90 - 0.1 * np.arange(1801)), np.radians(-180 + 0.1 * np.arange(3600))
        points = around(*(part.ravel() for part in np.meshgrid(rows, columns, indexing="ij")))
        far, near = triangles.query(points, k=3, workers=-1)
        if far[:, 0].max() * 6371 > 20:
            raise ValueError("ICON has a new grid")
        weights = 1 / np.maximum(far, 1e-6)
        np.save(self.folder / "near.npy", near.astype("i4"))
        np.save(self.folder / "weights.npy", (weights / weights.sum(axis=1, keepdims=True)).astype("f4"))

    @staticmethod
    def url(run, name, hours):
        return f"{DWD}/{name}/r/{stamp(run, '%Y-%m-%dT%H:%M')}/s/PT{hours:03}H00M.grib2"

    @staticmethod
    def newest(now):
        """The newest run that is out as far as it is used, or none if that is old."""
        latest = now // (6 * HOUR) * 6 * HOUR
        for run in range(latest, latest - 24 * HOUR, -6 * HOUR):
            try:
                for name in ("TOT_PREC", "ATHB_T"):
                    fetch(Icon.url(run, name, Icon.JOINED), 0, 0)
                return run
            except urllib.error.HTTPError:
                pass
        return None

    def field(self, name, hours):
        """A field as it comes. Two steps need each, so it stays in the folder."""
        file = self.folder / f"{name}-{hours}"
        if not file.exists():
            part = file.with_name(f"{file.name}.{time.monotonic_ns()}")
            part.write_bytes(fetch(self.url(self.run, name, hours)))
            part.rename(file)
        handle = eccodes.codes_new_from_message(file.read_bytes())
        try:
            return eccodes.codes_get_values(handle)
        finally:
            eccodes.codes_release(handle)

    def even(self, values):
        """The values of the triangles on an even grid."""
        near, weights = (np.load(self.folder / f"{name}.npy", mmap_mode="r") for name in ("near", "weights"))
        return np.einsum("ij,ij->i", values.astype("f4")[near], weights).reshape(1801, 3600)

    def step(self, root, layer, hours, path, level, other):
        """Writes a frame. `other` is the run of ECMWF that it gives way to."""
        if (root / path).exists():
            return
        span = 1 if hours <= self.HOURLY else 3
        if layer == "rain":
            # A sum since the start.
            grid = self.even(self.field("TOT_PREC", hours) - (self.field("TOT_PREC", hours - span))) / span
        else:
            # An average since the start, and what leaves is negative.
            before = self.field("ATHB_T", hours - span) * (hours - span)
            grid = clouds_by_heat(self.even(before - self.field("ATHB_T", hours) * hours) / span)
        if hours > self.HOURLY:
            theirs = forecast_rain if layer == "rain" else forecast_clouds
            part = (hours - self.HOURLY) / (self.JOINED + 3 - self.HOURLY)
            grid = grid * (1 - part) + theirs(other, (self.run - other) // HOUR + hours) * part
        write(root / path, layer, [grid], -180, 90, 0.1, level)

    def forecast(self, now, newest, pool, root):
        """The rain and the clouds from the last picture of the satellites on."""
        first = (now - self.run) // HOUR - 2
        for hours in [*range(max(first, 1), self.HOURLY + 1), *range(self.HOURLY + 3, self.JOINED + 1, 3)]:
            t, name = self.run + hours * HOUR, f"{stamp(self.run, '%Y%m%d%H')}-{hours:03}"
            by, path = ("dwd", f"icon-{name}")
            if hours > self.HOURLY:
                by, path = ("both", f"joined-{name}-{stamp(newest, '%Y%m%d%H')}")
            for layer in ("rain", "clouds"):
                level = FORECAST_LEVEL[layer]
                frame = {"time": t, "path": f"{layer}/{path}", "level": level, "seen": False, "by": by}
                yield [(layer, frame)], pool.submit(self.step, root, layer, hours, frame["path"], level, newest)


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
        frame = {"time": t, "path": path, "level": level, "seen": True, "by": "noaa"}
        yield [("rain", frame)], pool.submit(rain_frame, root / path, level, t, key)
    for t, path, level in clouds:
        frame = {"time": t, "path": path, "level": level, "seen": True, "by": "noaa"}
        yield [("clouds", frame)], pool.submit(clouds_frame, root / path, level, t, run_for(newest, t))


# Tropical storms

# What a strong one is called, by the letter of its part of the sea.
KINDS = dict.fromkeys("LEC", "hurricane") | {"W": "typhoon"}


def fixes(t):
    """Where the storms were at a time, by their number: name, longitude, latitude and wind in m/s.
    The US hurricane centre and the Navy's warning centre write this list for the whole world."""
    try:
        lines = fetch(f"{STORMS}/gfs.{stamp(t, '%Y%m%d/%H')}/atmos/gfs.t{stamp(t, '%H')}z.syndata.tcvitals.tm00")
    except urllib.error.HTTPError:
        # Not out yet.
        return {}
    found = {}
    for line in lines.decode().splitlines():
        # Everything has its place, so names may have spaces.
        name, words = line[9:18].strip(), line[19:].split()
        number, north, east, wind = line[5:8], words[2], words[3], float(words[9])
        # From 80 on they are tests, and rain that may become a storm.
        if int(number[:2]) >= 80 or wind < 0:
            continue
        if words[0] != stamp(t, "%Y%m%d") or words[1] != stamp(t, "%H%M"):
            continue
        signed = lambda word: float(word[:-1]) / 10 * (-1 if word[-1] in "SW" else 1)
        found[number] = name.title(), signed(east), signed(north), wind
    return found


def tracks(now):
    """Where ECMWF expects storms to go, from its newest forecast: lists of (time, longitude,
    latitude, wind)."""
    latest = now // (6 * HOUR) * 6 * HOUR
    for run in range(latest, latest - 36 * HOUR, -6 * HOUR):
        last = 360 if run % (12 * HOUR) == 0 else 144
        try:
            file = fetch(f"{ECMWF}/{stamp(run, '%Y%m%d/%Hz')}/ifs/0p25/oper/{stamp(run, '%Y%m%d%H')}0000-{last}h-oper-tf.bufr")
            break
        except urllib.error.HTTPError:
            pass
    else:
        return []
    found = []
    with tempfile.TemporaryFile() as copy:
        copy.write(file)
        copy.seek(0)
        while (handle := eccodes.codes_bufr_new_from_file(copy)) is not None:
            try:
                eccodes.codes_set(handle, "unpack", 1)
                read = lambda key: eccodes.codes_get_array(handle, key)
                hours = [0, *read("timePeriod")]
                # First where it was seen. Then, for each time, its middle and its strongest wind.
                east, north, wind = read("longitude")[1::2], read("latitude")[1::2], read("windSpeedAt10M")
                track = [(run + int(h) * HOUR, *map(float, at)) for h, *at in zip(hours, east, north, wind)]
                found.append([at for at in track if min(at) > -1000])
            except eccodes.CodesInternalError as error:
                print("without a track", repr(error))
            finally:
                eccodes.codes_release(handle)
    return [track for track in found if track]


def degrees_between(a, b):
    """How far two places are apart, given as longitude and latitude."""
    (east, north), (west, south) = np.radians(a), np.radians(b)
    cosine = np.sin(north) * np.sin(south) + np.cos(north) * np.cos(south) * np.cos(east - west)
    return np.degrees(np.arccos(np.clip(cosine, -1, 1)))


def storms(now):
    """The tropical storms of the week, wherever they are: {"id", "name", "kind", "seen", "ahead"}.
    The last two list where it was and where it is expected, as {"time", "lon", "lat", "wind"}."""
    latest = now // (6 * HOUR) * 6 * HOUR
    times = range(latest - BEHIND, latest + 1, 6 * HOUR)
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        lists = list(pool.map(fixes, times))
    found = {}
    for t, there in zip(times, lists):
        for number, (name, east, north, wind) in there.items():
            storm = found.setdefault(number, {"id": number, "kind": KINDS.get(number[2], "cyclone"), "seen": []})
            storm["name"] = name
            storm["seen"].append((t, east, north, wind))
    expected = tracks(now)
    fix = lambda at: dict(zip(("time", "lon", "lat", "wind"), (at[0], *(round(part, 1) for part in at[1:]))))
    for storm in found.values():
        last = storm["seen"][-1]
        # The track that is where the storm was last seen, if it is still there.
        near = []
        for track in expected if last[0] >= now - 18 * HOUR else []:
            there = min(track, key=lambda at: abs(at[0] - last[0]))
            if abs(there[0] - last[0]) <= 6 * HOUR:
                near.append((degrees_between(there[1:3], last[1:3]), track))
        far, track = min(near, default=(180, []))
        ahead = [at for at in track if last[0] < at[0] <= now + AHEAD + 6 * HOUR] if far < 4 else []
        storm["ahead"], storm["seen"] = [fix(at) for at in ahead], [fix(at) for at in storm["seen"]]
    return list(found.values())


def main():
    root = pathlib.Path(sys.argv[1])
    root.mkdir(parents=True, exist_ok=True)
    now = int(time.time())
    layers = {layer: [] for layer in SCALES}
    newest = newest_run(now, lambda run: [(now // (3 * HOUR) * 3 * HOUR + AHEAD - run) // HOUR])
    print("forecast of", stamp(newest, "%Y-%m-%d %H:%M"))
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ProcessPoolExecutor() as pool:
        try:
            run = Icon.newest(now)
            icon = Icon(run, folder) if run else None
        except Exception as error:
            # ECMWF has the same, every three hours.
            print("without ICON", repr(error)[:200])
            icon = None
        jobs = [*seen(now, newest, pool, root), *forecast(now, newest, icon, pool, root)]
        if icon:
            print("ICON of", stamp(run, "%Y-%m-%d %H:%M"))
            jobs += icon.forecast(now, newest, pool, root)
        for frames, job in jobs:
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
    index = root / "index.json"
    try:
        there = storms(now)
        print("storms:", ", ".join(f"{s['name']} {s['id']}, {len(s['ahead'])} ahead" for s in there) or "none")
    except Exception as error:
        # A storm does not go away because a list did not come.
        print("without new storms", repr(error)[:200])
        there = json.loads(index.read_text()).get("storms", []) if index.exists() else []
    more = {layer: layers.pop(layer) for layer in MORE}
    index.write_text(json.dumps({"made": now, "layers": layers, "more": more, "storms": there}, separators=(",", ":")))


if __name__ == "__main__":
    main()
