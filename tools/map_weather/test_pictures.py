import hashlib
import io
import json
import pathlib
import tempfile
import unittest
from unittest import mock

import numpy as np

from . import download, ecmwf, forecast, handover, icon
from .clock import FORECAST_RUNS_EVERY, HOUR
from .download import KeptDownloads
from .pyramid import level_with_cells_of

RUN = 1_798_000_000 // FORECAST_RUNS_EVERY * FORECAST_RUNS_EVERY
ECMWF_RUN = RUN - FORECAST_RUNS_EVERY
STEP_OF_ECMWF, HOUR_OF_ICON_ALONE, HOUR_OF_ICON_AND_ECMWF = 12, 7, 84
SURFACE_FIELDS = ("tprate", "ttr", "2t", "2d", "10u", "10v", "10fg", "10fg3")
ICON_TRIANGLES = 1000
SEEN = RUN + 5 * HOUR

DIGESTS_OF_ALPHA_54 = {
    "lead_into rain": "c58e3ddef260f6866e16591ab747cabf0abe372da0d3a08d2650f33da6a97f6e",
    "lead_into clouds": "20b67a61ef281d10cd90b3f631761a799f3c9a0950915e18876c5095c3780e99",
    "forecast rain": "4c5a26468efb88daef35146159ea41655f997342b795f008a56e1c3290bd32fd",
    "forecast clouds": "021b3c5c1870157ef810f8ccf8d297c6c87db2958d69a30cda7f2f957b913631",
    "forecast temperature": "a4b06fb2821e84764190f370e5b53b7dab3f79b70de09afdf68acf7b71c5d623",
    "forecast wind": "f8d3a51dd4bcfeaa27b045f293e98982ce928021be2611cb94ce6d3e37f07299",
    "forecast gusts": "3257caa27694cc2678317c19c94c7f05e87d412c55153c0e616f1fcdb7e3b7e9",
    "forecast humidity": "b6e9063f72a42dc00c50ae094648820c5e317367c3c5a712c1f0807cb03a777d",
    "icon rain 7": "2b2ef443d498336ce444d1e911d5cda2a6c26540ba11c5c6ee5adedf3e098a48",
    "icon rain 84": "26ddd182d6b64325303efdc8a6ff82b72f9d9224ae108da03e272b835abccac8",
    "icon clouds 7": "248f496fdeee6c55d9f5d4992ca4f2ddfbd6054ba54c3402710548dcc92187c1",
    "icon clouds 84": "ef04544a6612b06ad5cc1d2352df0a1e2d3aefe8c94887137e1a39ff2f369a60",
    "frames without last pictures": "171564e061713a4c9e8c38f376469d508c45cefbdb07871b582bd6feab16c08c",
    "frames with last pictures": "7e253878a97948a1d0da9c32363c3e6453256101cd3d34334a13b4845132da3f",
}


def waves(seed, shape):
    rows, columns = np.indices(shape, dtype="f8")
    return np.sin(rows / (37 + seed) + columns / (91 + seed)) * (1 + seed % 5) + seed


def as_file(array):
    file = io.BytesIO()
    np.save(file, array)
    return file.getvalue()


def read_file(message, *shape):
    return np.load(io.BytesIO(message))


def surface_field(name, hours):
    pattern = waves(SURFACE_FIELDS.index(name) * 7 + hours, ecmwf.SURFACE_SHAPE)
    if name == "tprate":
        return np.abs(pattern) / 3600 / 4
    if name == "ttr":
        return -(170 + 12 * waves(1, ecmwf.SURFACE_SHAPE)) * hours * 3600
    if name in ("2t", "2d"):
        return 273.15 + pattern * 3 - (2 if name == "2d" else 0)
    return pattern * 4


def icon_field(name, hours):
    pattern = waves(len(name), (1, ICON_TRIANGLES)).ravel() / 6
    if name == icon.RAIN_SINCE_START:
        return hours * (1.2 + pattern) + hours**1.3 * 0.1
    return -(150 + 60 * pattern)


class Server:
    def __init__(self):
        self.files, self.asked = {}, []
        for run, hours in [(RUN, STEP_OF_ECMWF), (ECMWF_RUN, (RUN - ECMWF_RUN) // HOUR + HOUR_OF_ICON_AND_ECMWF)]:
            self.add_surface(run, hours)
            self.add_surface(run, hours - 3)
        for name in (icon.RAIN_SINCE_START, icon.MEAN_HEAT_FLUX_SINCE_START):
            for hours in (HOUR_OF_ICON_ALONE, HOUR_OF_ICON_AND_ECMWF):
                span = 1 if hours <= icon.Icon.LAST_HOURLY_STEP else icon.Icon.LATE_STEPS_EVERY
                for at in (hours, hours - span):
                    self.files[icon.field_url(RUN, name, at)] = as_file(icon_field(name, at))

    def add_surface(self, run, hours):
        url = ecmwf.forecast_url(run, hours, "0p1", "fc-sfc")
        lines, grib = [], b""
        for name in SURFACE_FIELDS:
            message = as_file(surface_field(name, hours))
            lines.append(json.dumps({"param": name, "levtype": "sfc", "_offset": len(grib), "_length": len(message)}))
            grib += message
        self.files[url + ".index"] = "\n".join(lines).encode()
        self.files[url + ".grib2"] = grib

    def fetch(self, url, first=None, last=None):
        self.asked.append((url, first, last))
        file = self.files[url]
        return file if first is None else file[first : last + 1]


class NoPool:
    def submit(self, *job):
        return None


def digest_of_folder(folder):
    digest = hashlib.sha256()
    for path in sorted(folder.rglob("*")):
        if path.is_file():
            digest.update(str(path.relative_to(folder)).encode())
            digest.update(path.read_bytes())
    return digest.hexdigest()


def last_picture(layer, kept):
    picture = object.__new__(handover.LastPicture)
    picture.layer, picture.time, picture.file = layer, SEEN, kept.folder / f"last-{layer}.npz"
    seen = np.clip(waves(3 if layer == "rain" else 4, ecmwf.SURFACE_SHAPE) / 6 + 0.4, 0, 1).astype("f4")
    wind = np.stack([waves(5, ecmwf.HIGH_WIND_SHAPE), waves(6, ecmwf.HIGH_WIND_SHAPE)]).astype("f4") * 8
    np.savez(picture.file, seen=seen, wind=wind)
    return picture


def icon_without_its_grid(kept):
    the_icon = object.__new__(icon.Icon)
    the_icon.run, the_icon.kept = RUN, kept
    points = ecmwf.SURFACE_SHAPE[0] * ecmwf.SURFACE_SHAPE[1]
    near = np.arange(points * 3, dtype="i8").reshape(points, 3) * 7919 % ICON_TRIANGLES
    np.save(kept.folder / "near.npy", near.astype("i4"))
    np.save(kept.folder / "weights.npy", np.tile(np.array([0.5, 0.3, 0.2], dtype="f4"), (points, 1)))
    return the_icon


class PicturesOfTheMapJob(unittest.TestCase):
    def setUp(self):
        self.server = Server()
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.kept = KeptDownloads(folder.name)
        for patch in (
            mock.patch.object(download, "fetch", self.server.fetch),
            mock.patch.object(ecmwf, "values_from_date_line_and_north_pole", read_file),
            mock.patch.object(icon, "values_in_message_order", read_file),
        ):
            patch.start()
            self.addCleanup(patch.stop)

    def assert_like_alpha_54(self, name, digest):
        self.assertEqual(digest, DIGESTS_OF_ALPHA_54[name], name)

    def test_every_layer_of_ecmwf_is_drawn_as_before(self):
        for layer in ecmwf.PLANES:
            root = self.kept.folder / f"forecast-{layer}"
            frames = [(layer, {"path": f"{layer}/step", "level": 1})]
            forecast.write_step(self.kept, root, RUN, STEP_OF_ECMWF, frames, {})
            self.assert_like_alpha_54(f"forecast {layer}", digest_of_folder(root))

    def test_every_layer_of_icon_is_drawn_as_before_alone_and_with_ecmwf(self):
        the_icon = icon_without_its_grid(self.kept)
        for layer in icon.LAYERS_ICON_MAKES:
            for hours in (HOUR_OF_ICON_ALONE, HOUR_OF_ICON_AND_ECMWF):
                root = self.kept.folder / f"icon-{layer}-{hours}"
                the_icon.write_step(root, layer, hours, "step", 1, ECMWF_RUN, {})
                self.assert_like_alpha_54(f"icon {layer} {hours}", digest_of_folder(root))

    def test_a_picture_seen_leads_into_the_forecast_as_before(self):
        for layer in handover.SEEN_LAYERS:
            planned = ecmwf.PLANES[layer](self.kept, RUN, STEP_OF_ECMWF)[0]
            led = last_picture(layer, self.kept).lead_into(planned, RUN + (STEP_OF_ECMWF - 4) * HOUR)
            self.assert_like_alpha_54(f"lead_into {layer}", hashlib.sha256(np.ascontiguousarray(led)).hexdigest())

    def test_the_frames_and_their_paths_are_named_as_before(self):
        the_icon = icon_without_its_grid(self.kept)
        now = RUN + 3 * HOUR + 600
        seen_lately = {layer: last_picture(layer, self.kept) for layer in handover.SEEN_LAYERS}
        for name, last_pictures in (("without last pictures", {}), ("with last pictures", seen_lately)):
            for picture in last_pictures.values():
                picture.time = now - 2 * HOUR
            root = self.kept.folder
            jobs = [*forecast.jobs(now, RUN, the_icon, last_pictures, NoPool(), root, self.kept)]
            jobs += the_icon.jobs(now, ECMWF_RUN, last_pictures, NoPool(), root)
            frames = [frames for frames, _ in jobs]
            listed = json.dumps(frames, sort_keys=True).encode()
            self.assert_like_alpha_54(f"frames {name}", hashlib.sha256(listed).hexdigest())

    def test_a_file_is_downloaded_once_for_every_layer_and_hour_that_reads_it(self):
        for layer in ecmwf.PLANES:
            frames = [(layer, {"path": layer, "level": 0})]
            forecast.write_step(self.kept, self.kept.folder, RUN, STEP_OF_ECMWF, frames, {})
        self.assertEqual(len(self.server.asked), len(set(self.server.asked)), self.server.asked)


class LevelsOfThePictures(unittest.TestCase):
    def test_the_picture_seen_is_read_at_the_level_with_the_cells_of_the_forecast(self):
        self.assertEqual(handover.LEVEL_LIKE_THE_FORECAST, 2)

    def test_no_level_has_cells_of_a_size_between_two_levels(self):
        with self.assertRaises(AssertionError):
            level_with_cells_of(0.3)


if __name__ == "__main__":
    unittest.main()
