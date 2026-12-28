from . import ecmwf
from .clock import AHEAD, BEHIND, FORECAST_STEPS_EVERY, HOUR, rounded_down, stamp
from .handover import SEEN_LAYERS, is_seen, path_that_changes_with_the_last_picture
from .icon import LAYERS_ICON_MAKES, Icon
from .pyramid import LAYERS, Grid, frame, write

PAST_LEVEL = 1


def write_step(kept, root, run, hours, frames, last_pictures):
    for layer, wanted in frames:
        path = root / wanted["path"]
        if path.exists():
            continue
        planes = ecmwf.PLANES[layer](kept, run, hours)
        if layer in last_pictures:
            planes = [last_pictures[layer].lead_into(planes[0], run + hours * HOUR)]
        write(path, layer, Grid(planes, ecmwf.SURFACE_STEP_DEGREES), wanted["level"])


def jobs(now, newest, icon, last_pictures, pool, root, kept):
    this_step = rounded_down(now, FORECAST_STEPS_EVERY)
    unseen_layers = [layer for layer in LAYERS if layer not in SEEN_LAYERS]
    layers_icon_leaves = [layer for layer in LAYERS if layer not in LAYERS_ICON_MAKES]
    for t in range(this_step - BEHIND, this_step + AHEAD + 1, FORECAST_STEPS_EVERY):
        run = ecmwf.best_settled_run(newest, t)
        hours = (t - run) // HOUR
        name = f"{stamp(run, '%Y%m%d%H')}-{hours:03}"
        if t < this_step:
            frames = [(layer, frame(t, f"{layer}/past-{name}", PAST_LEVEL, "ecmwf")) for layer in unseen_layers]
        else:
            has_icon = icon and t <= icon.run + Icon.LAST_HOUR * HOUR
            frames = [
                (
                    layer,
                    frame(
                        t,
                        path_that_changes_with_the_last_picture(last_pictures, layer, name, t),
                        LAYERS[layer].forecast_level,
                        "ecmwf",
                    ),
                )
                for layer in (layers_icon_leaves if has_icon else LAYERS)
                if not is_seen(last_pictures, layer, t)
            ]
        yield frames, pool.submit(write_step, kept, root, run, hours, frames, last_pictures)
