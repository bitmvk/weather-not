import pathlib
import time

import numpy as np
from scipy.spatial import cKDTree

from . import ecmwf
from .clock import DAY, HOUR, runs_back_from, stamp
from .download import fetch, first_published
from .grib import values_in_message_order
from .handover import SEEN_LAYERS, is_seen, path_that_changes_with_the_last_picture
from .pyramid import LAYERS, Grid, frame, write

SERVER = "https://opendata.dwd.de/weather/nwp/v1/m/icon/p"
RAIN_SINCE_START = "TOT_PREC"
MEAN_HEAT_FLUX_SINCE_START = "ATHB_T"
EARTH_RADIUS_KM = 6371
FARTHEST_TRIANGLE_KM = 20
TRIANGLES_BLENDED = 3


def field_url(run, name, hours):
    return f"{SERVER}/{name}/r/{stamp(run, '%Y-%m-%dT%H:%M')}/s/PT{hours:03}H00M.grib2"


def points_on_unit_sphere(lat, lon):
    return np.stack([np.cos(lat) * np.cos(lon), np.cos(lat) * np.sin(lon), np.sin(lat)], axis=-1).astype("f4")


class Icon:
    LAST_HOURLY_STEP = 78
    LAST_HOUR = 90
    LATE_STEPS_EVERY = 3

    def __init__(self, run, folder):
        self.run, self.folder = run, pathlib.Path(folder)
        triangle_centres = (np.radians(self.field(name, 0)) for name in ("CLAT", "CLON"))
        triangles = cKDTree(points_on_unit_sphere(*triangle_centres))
        row_count, column_count = ecmwf.SURFACE_SHAPE
        rows = np.radians(90 - ecmwf.SURFACE_STEP_DEGREES * np.arange(row_count))
        columns = np.radians(-180 + ecmwf.SURFACE_STEP_DEGREES * np.arange(column_count))
        points = points_on_unit_sphere(*(part.ravel() for part in np.meshgrid(rows, columns, indexing="ij")))
        far, near = triangles.query(points, k=TRIANGLES_BLENDED, workers=-1)
        if far[:, 0].max() * EARTH_RADIUS_KM > FARTHEST_TRIANGLE_KM:
            raise ValueError("ICON has a new grid")
        weights = 1 / np.maximum(far, 1e-6)
        np.save(self.folder / "near.npy", near.astype("i4"))
        np.save(self.folder / "weights.npy", (weights / weights.sum(axis=1, keepdims=True)).astype("f4"))

    @staticmethod
    def newest_run(now):
        def ask(run):
            for name in (RAIN_SINCE_START, MEAN_HEAT_FLUX_SINCE_START):
                fetch(field_url(run, name, Icon.LAST_HOUR), 0, 0)

        published = first_published(runs_back_from(now, DAY), ask)
        return published and published[0]

    def field(self, name, hours):
        kept = self.folder / f"{name}-{hours}"
        if not kept.exists():
            unfinished = kept.with_name(f"{kept.name}.{time.monotonic_ns()}")
            unfinished.write_bytes(fetch(field_url(self.run, name, hours)))
            unfinished.rename(kept)
        return values_in_message_order(kept.read_bytes())

    def on_even_grid(self, triangle_values):
        near, weights = (np.load(self.folder / f"{name}.npy", mmap_mode="r") for name in ("near", "weights"))
        blended = np.einsum("ij,ij->i", triangle_values.astype("f4")[near], weights)
        return blended.reshape(ecmwf.SURFACE_SHAPE)

    def amount(self, layer, hours):
        span = 1 if hours <= self.LAST_HOURLY_STEP else self.LATE_STEPS_EVERY
        if layer == "rain":
            fallen = self.field(RAIN_SINCE_START, hours) - self.field(RAIN_SINCE_START, hours - span)
            return self.on_even_grid(fallen) / span
        leaving_until_before = self.field(MEAN_HEAT_FLUX_SINCE_START, hours - span) * (hours - span)
        leaving = leaving_until_before - self.field(MEAN_HEAT_FLUX_SINCE_START, hours) * hours
        return ecmwf.clouds_as_satellites_see_heat(self.on_even_grid(leaving) / span)

    def share_of_ecmwf(self, hours):
        first_hour_of_ecmwf_alone = self.LAST_HOUR + self.LATE_STEPS_EVERY
        return max(hours - self.LAST_HOURLY_STEP, 0) / (first_hour_of_ecmwf_alone - self.LAST_HOURLY_STEP)

    def write_step(self, root, layer, hours, path, level, ecmwf_run, last_pictures):
        if (root / path).exists():
            return
        amount = self.amount(layer, hours)
        share = self.share_of_ecmwf(hours)
        if share > 0:
            theirs = ecmwf.PLANES[layer](ecmwf_run, (self.run - ecmwf_run) // HOUR + hours)[0]
            amount = amount * (1 - share) + theirs * share
        if layer in last_pictures:
            amount = last_pictures[layer].lead_into(amount, self.run + hours * HOUR)
        write(root / path, layer, Grid([amount], ecmwf.SURFACE_STEP_DEGREES), level)

    def jobs(self, now, ecmwf_run, last_pictures, pool, root):
        two_hours_back = (now - self.run) // HOUR - 2
        hourly = range(max(two_hours_back, 1), self.LAST_HOURLY_STEP + 1)
        late = range(self.LAST_HOURLY_STEP + self.LATE_STEPS_EVERY, self.LAST_HOUR + 1, self.LATE_STEPS_EVERY)
        for hours in [*hourly, *late]:
            t, step_name = self.run + hours * HOUR, f"{stamp(self.run, '%Y%m%d%H')}-{hours:03}"
            if self.share_of_ecmwf(hours) > 0:
                by, name = "both", f"joined-{step_name}-{stamp(ecmwf_run, '%Y%m%d%H')}"
            else:
                by, name = "dwd", f"icon-{step_name}"
            for layer in SEEN_LAYERS:
                if is_seen(last_pictures, layer, t):
                    continue
                level = LAYERS[layer].forecast_level
                path = path_that_changes_with_the_last_picture(last_pictures, layer, name, t)
                job = pool.submit(self.write_step, root, layer, hours, path, level, ecmwf_run, last_pictures)
                yield [(layer, frame(t, path, level, by))], job
