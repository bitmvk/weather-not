import pathlib
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

USAGE = "draw.py <folder with the city_*.npz of city.py> <folder for the pictures>, needs numpy, scipy, pillow"
PIXELS_IN_A_POINT = 6
LEFT_TOP_WIDE_TALL_OF_THE_STREET = (8, 0, 344, 420)
LEFT_TOP_WIDE_TALL_OF_THE_SKYLINE = (2, 22, 356, 226)
SHIPPED_PIXELS_IN_A_POINT = 3
SHADES_OF_INK, SHADES_OF_MIST = 16, 61
ROOF, GLASS, EAVES, POSTS_AND_WIRES, LAMP, ROAD, PAVEMENT = 2, 4, 5, 7, 8, 9, 10


def passes(folder, view, light):
    with np.load(folder / f"city_{view}_{light}.npz") as kept:
        return {name: kept[name] for name in kept}


def edges(seen, near=45, far=70):
    distance = np.clip(seen["z"], 0, 5000)
    thing, material, normal = seen["ob"], seen["ma"], seen["n"].astype("f4")
    drawn = np.zeros(distance.shape, bool)
    for axis in (0, 1):
        def after(a):
            return np.roll(a, -1, axis)

        nearest = np.minimum(distance, after(distance))
        other = material != after(material)
        folds = ((normal * after(normal)).sum(-1) < 0.86) & (nearest < far)
        steps = (np.abs(distance - after(distance)) / np.maximum(nearest, 1) > 0.045) & (nearest < far)
        roofs = (material == ROOF) | (after(material) == ROOF) | ((material == GLASS) & (nearest < 110))
        drawn |= thing != after(thing)
        drawn |= ((other & (nearest < far)) | folds) & (nearest < near)
        drawn |= steps | (other & (nearest < 160) & roofs)
        drawn |= other & (nearest < min(far, near * 1.5)) & (material + after(material) != 3)
    drawn[-1] = drawn[:, -1] = False
    return drawn, distance


def thicker_when_near(drawn, distance):
    lines = np.zeros(drawn.shape, bool)
    for since, until, radius in ((0, 22, 2), (22, 60, 1), (60, 9e9, 1)):
        part = drawn & (distance >= since) & (distance < until)
        y, x = np.mgrid[-radius : radius + 1, -radius : radius + 1]
        reach = radius if radius < 1.5 else radius - 0.3
        lines |= ndimage.binary_dilation(part, x * x + y * y <= reach * reach + 0.3)
    return lines


def hatches(shape):
    tall, wide = shape
    y, x = np.mgrid[0:tall, 0:wide]
    noise = np.random.RandomState(1).randn(tall // 2 + 1, wide // 2 + 1)
    hand = ndimage.gaussian_filter(noise, 2.2).repeat(2, 0).repeat(2, 1)[:tall, :wide] * 9
    slanted = ((x * 0.55 + y * 0.83 + hand * 2.2) % 11) / 11
    level = ((y + hand * 1.6) % 9) / 9
    upright = ((x + hand * 1.4) % 9) / 9
    return slanted, level, upright


class Street:
    def __init__(self, seen):
        drawn, self.distance = edges(seen)
        self.lines = thicker_when_near(drawn, self.distance)
        self.material, self.normal = seen["ma"], seen["n"].astype("f4")
        self.sky = seen["ob"] == 0
        self.is_in_shadow = seen["di"].astype("f4") < 0.10
        self.wires = (seen["ob"] >= 970) & (seen["ob"] < 980)
        self.slanted, self.level, self.upright = hatches(self.sky.shape)
        self.looks_up = (self.normal[..., 2] > 0.45) & ~self.sky
        self.lamps = self.material == LAMP

    def by_day(self):
        far = np.clip((self.distance - 50) / 110, 0, 1)
        glass = self.material == GLASS
        paper = np.ones(self.sky.shape)
        paper[(self.material == ROOF) & ~self.is_in_shadow & (self.slanted < 0.38)] = 0
        paper[(self.material == ROAD) & ~self.is_in_shadow & (self.level < 0.12)] = 0
        paper[(self.is_in_shadow & (self.upright >= far * 0.62)) | (glass & (self.distance < 120))] = 0
        paper[self.is_in_shadow & ~glass & self.lines & (self.distance < 60)] = 0.55
        paper[self.lines & ~self.is_in_shadow] = 0
        return paper

    def by_night(self):
        far = np.clip((self.distance - 50) / 110, 0, 1)
        roof, glass = self.material == ROOF, self.material == GLASS
        is_lit = ~self.is_in_shadow & ~self.sky
        paper = np.zeros(self.sky.shape)
        paper[is_lit & ~roof & ~glass & (self.level < 0.30 * (1 - 0.5 * far))] = 0.8
        paper[is_lit & roof & (self.slanted < 0.16)] = 0.7
        lines = self.lines & ~self.sky
        paper[lines] = (0.62 * (1 - far * 0.45) + 0.02)[lines]
        paper[(self.material == ROAD) & ~lines] = 0
        return paper

    def reflections(self, light, calm):
        tall, wide = self.sky.shape
        road = self.material == ROAD
        y, x = np.mgrid[0:tall, 0:wide]
        horizon = np.argwhere(road).min(0)[0]
        sway = ndimage.gaussian_filter1d(np.random.RandomState(3).randn(wide), 30) * 900 * (1 - calm)
        mirrored = light[np.clip((2 * horizon - y - sway).astype(int), 0, tall - 1), x]
        noise = np.random.RandomState(5).randn(tall // 4 + 1, wide // 4 + 1)
        ripples = ndimage.gaussian_filter(noise, (1.2, 22)).repeat(4, 0).repeat(4, 1)[:tall, :wide]
        ripples /= ripples.std()
        return (mirrored > 0.4) & road & (ripples > -0.15 - calm + (y - horizon) / tall * 1.6)

    def under_snow(self, paper, white):
        paper = paper.copy()
        ground = np.isin(self.material, (ROAD, PAVEMENT))
        lies = self.looks_up | ground | (self.material == ROOF)
        paper[lies] = white
        dents = (ground & (self.level < 0.13) & (self.slanted < 0.5)) | self.tracks_of_wheels()
        paper[(self.lines & lies & ~ground) | dents] = 0 if white > 0.9 else 0.2
        return paper

    def tracks_of_wheels(self):
        across_a_step_down = (-0.62, -0.30, 0.42, 0.74)
        half_a_tyre = 0.035
        road = self.material == ROAD
        y, x = np.mgrid[0 : road.shape[0], 0 : road.shape[1]]
        horizon = np.argwhere(road).min(0)[0]
        vanishing = np.argwhere(road[horizon + 8])[:, 0].mean()
        ragged = (self.slanted - 0.5) * 0.03
        lean = (x - vanishing) / np.maximum(y - horizon, 1) + ragged
        near = np.min([np.abs(lean - track) for track in across_a_step_down], 0) < half_a_tyre
        return road & near & (self.level < 0.62)

    def with_icicles(self, paper, white):
        paper = paper.copy()
        chance = np.random.RandomState(8)
        above = np.roll(self.wires | (self.material == EAVES), 1, 0) & ~(self.wires | (self.material == EAVES))
        for y, x in np.argwhere(above & (self.distance < 60)):
            if x % 7 == 0 and chance.rand() < 0.55:
                long = int(chance.uniform(4, 30) * min(1.0, 18 / self.distance[y - 1, x]))
                for down in range(long):
                    half = round(2.2 * (1 - down / long))
                    if y + down < paper.shape[0]:
                        paper[y + down, max(0, x - half) : x + half + 1] = white
        return paper

    def in_mist(self, paper, air):
        share = 1 - np.exp(-np.maximum(self.distance - 6, 0) / 30)
        share[self.sky] = 1
        return paper * (1 - share) + air * share


def shipped(channels, shades, window):
    left, top, wide, tall = (edge * PIXELS_IN_A_POINT for edge in window)
    size = tuple(edge * SHIPPED_PIXELS_IN_A_POINT // PIXELS_IN_A_POINT for edge in (wide, tall))

    def small(channel, levels):
        whole = Image.fromarray((channel.astype("f4") * 255).astype("u1"))
        cut = whole.crop((left, top, left + wide, top + tall)).resize(size, Image.LANCZOS)
        return np.round(np.asarray(cut) / 255 * (levels - 1)) * (255 / (levels - 1))

    drawing, sky, spot = channels
    return np.stack([small(drawing, shades), small(sky, 8), small(spot, 8)], -1).round().astype("u1")


def main():
    if len(sys.argv) != 3:
        sys.exit(USAGE)
    source, target = map(pathlib.Path, sys.argv[1:3])
    clear, grey, night = (Street(passes(source, "street", light)) for light in ("clear", "rain", "night"))
    day, dull, dark = clear.by_day(), grey.by_day(), night.by_night()
    dull[grey.lamps] = 0
    nothing = np.zeros_like(clear.sky)

    def wet(street, paper, calm):
        light = np.where(street.sky | street.lamps, 1.0, 0.0) if street is night else np.where(street.sky, 1.0, paper)
        if street is night:
            light = np.where(street.lamps, 1.0, paper * 0.6)
        return street.reflections(light, calm)

    pictures = {
        "sunny": (clear, day, nothing),
        "dull": (grey, dull, grey.lamps),
        "wet": (grey, dull, grey.lamps | wet(grey, dull, 0)),
        "icy": (grey, grey.with_icicles(dull, 1.0), grey.lamps | wet(grey, dull, 0.9)),
        "snowy": (grey, grey.under_snow(dull, 1.0), grey.lamps),
        "misty": (grey, grey.in_mist(dull, 0.78), grey.lamps & (grey.distance < 40)),
        "night": (night, dark, night.lamps),
        "wet-night": (night, dark, night.lamps | wet(night, dark, 0)),
        "icy-night": (night, night.with_icicles(dark, 0.9), night.lamps | wet(night, dark, 0.9)),
        "snowy-night": (night, night.under_snow(dark, 0.72), night.lamps),
        "misty-night": (night, night.in_mist(dark, 0.17), night.lamps & (night.distance < 40)),
    }
    target.mkdir(parents=True, exist_ok=True)

    def save(name, channels, shades, window):
        Image.fromarray(shipped(channels, shades, window)).save(
            target / f"{name}.webp", lossless=True, quality=100, method=6
        )

    for name, (street, paper, spot) in pictures.items():
        spot = spot & (~street.lines | (street.material == ROAD))
        shades = SHADES_OF_MIST if name.startswith("misty") else SHADES_OF_INK
        save(name, (paper, street.sky, spot), shades, LEFT_TOP_WIDE_TALL_OF_THE_STREET)
    roofs = Street(passes(source, "roofs", "clear"))
    drawn = np.where(roofs.sky, 1.0, roofs.by_day())
    save("roofs", (drawn, roofs.sky, nothing), SHADES_OF_INK, LEFT_TOP_WIDE_TALL_OF_THE_SKYLINE)


if __name__ == "__main__":
    main()
