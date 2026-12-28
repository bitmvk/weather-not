import argparse
import concurrent.futures
import json
import pathlib
import shutil
import tempfile
import time

from map_weather import ecmwf, forecast, satellites
from map_weather.clock import AHEAD, FORECAST_STEPS_EVERY, rounded_down, stamp
from map_weather.download import KeptDownloads
from map_weather.handover import SEEN_LAYERS, LastPicture
from map_weather.icon import Icon
from map_weather.pyramid import LAYERS
from map_weather.storms import storms_of_the_week

FEWEST_FORECAST_FRAMES_TO_PUBLISH = 30


def shortened(error):
    return repr(error)[:200]


def newest_icon(now, kept):
    try:
        run = Icon.newest_run(now)
        return Icon(run, kept) if run else None
    except Exception as error:
        print("without ICON", shortened(error))
        return None


def add_finished_frames(jobs, frames_by_layer):
    for frames, job in jobs:
        try:
            job.result()
        except Exception as error:
            print("without", frames[0][1]["path"], shortened(error))
            continue
        for layer, frame in frames:
            frames_by_layer[layer].append(frame)


def last_pictures_seen(frames_by_layer, root, newest_forecast, kept):
    last_pictures = {}
    for layer in SEEN_LAYERS:
        try:
            frame = max(frames_by_layer[layer], key=lambda frame: frame["time"])
            run = ecmwf.best_settled_run(newest_forecast, frame["time"])
            last_pictures[layer] = LastPicture(layer, root, frame, run, kept)
        except Exception as error:
            print("without the last", layer, shortened(error))
    return last_pictures


def frames_of_every_layer(now, root):
    frames_by_layer = {layer: [] for layer in LAYERS}
    newest = ecmwf.newest_run(now, rounded_down(now, FORECAST_STEPS_EVERY) + AHEAD)
    print("forecast of", stamp(newest, "%Y-%m-%d %H:%M"))
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ProcessPoolExecutor() as pool:
        kept = KeptDownloads(folder)
        icon = newest_icon(now, kept)
        add_finished_frames([*satellites.jobs(now, newest, pool, root, kept)], frames_by_layer)
        last_pictures = last_pictures_seen(frames_by_layer, root, newest, kept)
        jobs = [*forecast.jobs(now, newest, icon, last_pictures, pool, root, kept)]
        if icon:
            print("ICON of", stamp(icon.run, "%Y-%m-%d %H:%M"))
            jobs += icon.jobs(now, newest, last_pictures, pool, root)
        add_finished_frames(jobs, frames_by_layer)
    for frames in frames_by_layer.values():
        frames.sort(key=lambda frame: frame["time"])
    return frames_by_layer


def refuse_to_publish_a_short_forecast(now, frames_by_layer):
    ahead = [len([frame for frame in frames if frame["time"] > now]) for frames in frames_by_layer.values()]
    if min(ahead) < FEWEST_FORECAST_FRAMES_TO_PUBLISH:
        raise RuntimeError(f"too little of the forecast to publish: {ahead}")


def remove_what_neither_this_list_nor_the_last_names(root, frames_by_layer, last_list):
    last_frames_by_layer = last_list["layers"] | last_list["more"]
    for layer, frames in frames_by_layer.items():
        keep = {frame["path"] for frame in [*frames, *last_frames_by_layer.get(layer, [])]}
        for path in (root / layer).iterdir():
            if f"{layer}/{path.name}" not in keep:
                shutil.rmtree(path)
        print(layer, len(frames), "frames,", sum(frame["seen"] for frame in frames), "seen")


def storms_or_those_of_the_last_list(now, last_list):
    try:
        storms = storms_of_the_week(now)
        print("storms:", ", ".join(f"{s['name']} {s['id']}, {len(s['ahead'])} ahead" for s in storms) or "none")
        return storms
    except Exception as error:
        print("without new storms", shortened(error))
        return last_list.get("storms", [])


def main():
    parser = argparse.ArgumentParser(
        description="Cuts the world's weather into small pictures for the app's map. "
        "It adds what is new to the folder and removes what is over, so keep the folder between two runs."
    )
    parser.add_argument("folder", type=pathlib.Path)
    root = parser.parse_args().folder
    root.mkdir(parents=True, exist_ok=True)
    index = root / "index.json"
    now = int(time.time())
    frames_by_layer = frames_of_every_layer(now, root)
    refuse_to_publish_a_short_forecast(now, frames_by_layer)
    last_list = json.loads(index.read_text()) if index.exists() else {"layers": {}, "more": {}}
    remove_what_neither_this_list_nor_the_last_names(root, frames_by_layer, last_list)
    storms = storms_or_those_of_the_last_list(now, last_list)
    known, more = (
        {layer: frames for layer, frames in frames_by_layer.items() if LAYERS[layer].breaks_apps_up_to_alpha_20 == is_new}
        for is_new in (False, True)
    )
    index.write_text(json.dumps({"made": now, "layers": known, "more": more, "storms": storms}, separators=(",", ":")))


if __name__ == "__main__":
    main()
