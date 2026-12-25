import concurrent.futures
import tempfile

import eccodes
import numpy as np

from .clock import AHEAD, BEHIND, FORECAST_RUNS_EVERY, HOUR, rounded_down, runs_back_from, stamp
from .download import fetch, first_published
from .ecmwf import forecast_url

SERVER = "https://noaa-gfs-bdp-pds.s3.amazonaws.com"
FIRST_NUMBER_OF_TESTS_AND_RAIN_THAT_MAY_BECOME_A_STORM = 80
NAMES_OF_STRONG_STORMS_BY_SEA = {"L": "hurricane", "E": "hurricane", "C": "hurricane", "W": "typhoon"}
MISSING_IN_BUFR = -1000
WHERE_IT_WAS_SEEN, CENTRE_AND_STRONGEST_WIND = 1, 2
EVERY_CENTRE = slice(WHERE_IT_WAS_SEEN, None, CENTRE_AND_STRONGEST_WIND)
STORM_IS_ALIVE_FOR = 18 * HOUR
FARTHEST_TRACK_DEGREES = 4


def signed_degrees(tenths_with_side):
    degrees, side = float(tenths_with_side[:-1]) / 10, tenths_with_side[-1]
    return degrees * (-1 if side in "SW" else 1)


def places_in_vitals(text, t):
    found = {}
    for line in text.splitlines():
        number, name, words = line[5:8], line[9:18].strip(), line[19:].split()
        day, hour, north, east, wind = words[0], words[1], words[2], words[3], float(words[9])
        if int(number[:2]) >= FIRST_NUMBER_OF_TESTS_AND_RAIN_THAT_MAY_BECOME_A_STORM or wind < 0:
            continue
        if (day, hour) != (stamp(t, "%Y%m%d"), stamp(t, "%H%M")):
            continue
        found[number] = name.title(), signed_degrees(east), signed_degrees(north), wind
    return found


def places_seen(t):
    def ask(run):
        return fetch(f"{SERVER}/gfs.{stamp(run, '%Y%m%d/%H')}/atmos/gfs.t{stamp(run, '%H')}z.syndata.tcvitals.tm00")

    published = first_published([t], ask)
    return places_in_vitals(published[1].decode(), t) if published else {}


def newest_tracks(now):
    def ask(run):
        last_hour = 360 if run % (12 * HOUR) == 0 else 144
        return fetch(forecast_url(run, last_hour, "0p25", "tf") + ".bufr")

    published = first_published(runs_back_from(now, 36 * HOUR), ask)
    if not published:
        return []
    run, file = published
    tracks = []
    with tempfile.TemporaryFile() as copy:
        copy.write(file)
        copy.seek(0)
        while (handle := eccodes.codes_bufr_new_from_file(copy)) is not None:
            try:
                tracks.append(read_track(handle, run))
            except eccodes.CodesInternalError as error:
                print("without a track", repr(error))
            finally:
                eccodes.codes_release(handle)
    return [track for track in tracks if track]


def read_track(handle, run):
    def read(key):
        return eccodes.codes_get_array(handle, key)

    eccodes.codes_set(handle, "unpack", 1)
    hours = [0, *read("timePeriod")]
    east, north = read("longitude")[EVERY_CENTRE], read("latitude")[EVERY_CENTRE]
    track = [
        (run + int(hour) * HOUR, *map(float, place))
        for hour, *place in zip(hours, east, north, read("windSpeedAt10M"))
    ]
    return [place for place in track if min(place) > MISSING_IN_BUFR]


def degrees_between(a, b):
    (east, north), (west, south) = np.radians(a), np.radians(b)
    cosine = np.sin(north) * np.sin(south) + np.cos(north) * np.cos(south) * np.cos(east - west)
    return np.degrees(np.arccos(np.clip(cosine, -1, 1)))


def closest_track(tracks, last):
    near = []
    for track in tracks:
        there = min(track, key=lambda place: abs(place[0] - last[0]))
        if abs(there[0] - last[0]) <= FORECAST_RUNS_EVERY:
            near.append((degrees_between(there[1:3], last[1:3]), track))
    far, track = min(near, default=(180, []))
    return track if far < FARTHEST_TRACK_DEGREES else []


def fix(place):
    time, *numbers = place
    return dict(zip(("time", "lon", "lat", "wind"), (time, *(round(number, 1) for number in numbers))))


def with_seen_and_expected(seen_at_each_time, tracks, now):
    storms = {}
    for t, places in seen_at_each_time:
        for number, (name, east, north, wind) in places.items():
            kind = NAMES_OF_STRONG_STORMS_BY_SEA.get(number[2], "cyclone")
            storm = storms.setdefault(number, {"id": number, "kind": kind, "seen": []})
            storm["name"] = name
            storm["seen"].append((t, east, north, wind))
    for storm in storms.values():
        last = storm["seen"][-1]
        is_alive = last[0] >= now - STORM_IS_ALIVE_FOR
        track = closest_track(tracks, last) if is_alive else []
        storm["ahead"] = [fix(place) for place in track if last[0] < place[0] <= now + AHEAD + FORECAST_RUNS_EVERY]
        storm["seen"] = [fix(place) for place in storm["seen"]]
    return list(storms.values())


def storms_of_the_week(now):
    latest = rounded_down(now, FORECAST_RUNS_EVERY)
    times = range(latest - BEHIND, latest + 1, FORECAST_RUNS_EVERY)
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        seen_at_each_time = list(zip(times, pool.map(places_seen, times)))
    return with_seen_and_expected(seen_at_each_time, newest_tracks(now), now)
