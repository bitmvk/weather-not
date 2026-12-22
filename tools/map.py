"""Makes the map that is built into the app out of Natural Earth's files (public domain).

Usage: python3 tools/map.py <folder with the GeoJSON files> assets/map

The files are ne_10m_{land,minor_islands,lakes,admin_0_boundary_lines_land,populated_places_simple}
from https://github.com/nvkelso/natural-earth-vector/tree/master/geojson.

shapes.bin holds four groups: land, lakes, borders, disputed borders. A group is a count of lines
(u32) and then each line: a count of points (u32) and its points, longitude and latitude as i16,
where 32767 is 180 degrees. Everything is little endian.
"""

import json
import struct
import sys

SOURCE, OUT = sys.argv[1:3]
# About 600 metres, which is as fine as an i16 gets and finer than the map can be zoomed.
CLOSE = 0.006


def features(name):
    with open(f"{SOURCE}/ne_10m_{name}.geojson") as file:
        return json.load(file)["features"]


def lines(geometry):
    kind, points = geometry["type"], geometry["coordinates"]
    if kind == "LineString":
        return [points]
    if kind in ("Polygon", "MultiLineString"):
        return points
    return [ring for polygon in points for ring in polygon]


def thin(points):
    """Drops the points that hardly change the line (Douglas and Peucker's method)."""
    keep, todo = {0, len(points) - 1}, [(0, len(points) - 1)]
    while todo:
        first, last = todo.pop()
        (x0, y0), (x1, y1) = points[first][:2], points[last][:2]
        dx, dy = x1 - x0, y1 - y0
        length = dx * dx + dy * dy
        far, at = 0.0, None
        for i in range(first + 1, last):
            x, y = points[i][0] - x0, points[i][1] - y0
            t = min(1.0, max(0.0, (x * dx + y * dy) / length)) if length else 0.0
            off = (x - t * dx) ** 2 + (y - t * dy) ** 2
            if off > far:
                far, at = off, i
        if far > CLOSE**2:
            keep.add(at)
            todo += [(first, at), (at, last)]
    return [points[i] for i in sorted(keep)]


def pack(group, least):
    out = []
    for line in group:
        line = thin(line)
        if len(line) >= least:
            numbers = [round(v / 180 * 32767) for x, y, *_ in line for v in (x, y)]
            out.append(struct.pack(f"<I{len(numbers)}h", len(line), *numbers))
    print(len(out), "lines,", sum(map(len, out)) // 4, "points")
    return struct.pack("<I", len(out)) + b"".join(out)


land = [ring for name in ("land", "minor_islands") for f in features(name) for ring in lines(f["geometry"])]
lakes = [ring for f in features("lakes") if f["properties"]["scalerank"] <= 6 for ring in lines(f["geometry"])]
borders, disputed = [], []
for f in features("admin_0_boundary_lines_land"):
    agreed = f["properties"]["FEATURECLA"].startswith("International boundary")
    (borders if agreed else disputed).extend(lines(f["geometry"]))
with open(f"{OUT}/shapes.bin", "wb") as file:
    file.write(pack(land, 4) + pack(lakes, 4) + pack(borders, 2) + pack(disputed, 2))

# Name, longitude, latitude, and how soon it shows (0 is a world city), the most important first.
towns = [f["properties"] for f in features("populated_places_simple")]
towns.sort(key=lambda t: (t["scalerank"], -t["pop_max"]))
with open(f"{OUT}/towns.tsv", "w") as file:
    for t in towns:
        file.write(f"{t['name']}\t{t['longitude']:.3f}\t{t['latitude']:.3f}\t{t['scalerank']}\n")
print(len(towns), "towns")
