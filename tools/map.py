import argparse
import json

from packed import count, step

NATURAL_EARTH = "https://github.com/nvkelso/natural-earth-vector/tree/master/geojson"
FILES = "ne_10m_{land,minor_islands,lakes,admin_0_boundary_lines_land,populated_places_simple}.geojson"
UNITS_IN_HALF_A_TURN = 32767
ABOUT_600_METRES_IN_DEGREES = 0.006
LARGEST_LAKES = 6
FEWEST_POINTS_OF_A_RING = 4
FEWEST_POINTS_OF_A_LINE = 2
LEFT_TO_RIGHT_MARK = "\u200e"


def features(source, name):
    with open(f"{source}/ne_10m_{name}.geojson") as file:
        return json.load(file)["features"]


def lines(geometry):
    kind, points = geometry["type"], geometry["coordinates"]
    if kind == "LineString":
        return [points]
    if kind in ("Polygon", "MultiLineString"):
        return points
    return [ring for polygon in points for ring in polygon]


def squared_distance_to_segment(point, start, end):
    (x0, y0), (x1, y1) = start[:2], end[:2]
    dx, dy = x1 - x0, y1 - y0
    length = dx * dx + dy * dy
    x, y = point[0] - x0, point[1] - y0
    along = min(1.0, max(0.0, (x * dx + y * dy) / length)) if length else 0.0
    return (x - along * dx) ** 2 + (y - along * dy) ** 2


def thinned_by_douglas_and_peucker(points):
    keep, todo = {0, len(points) - 1}, [(0, len(points) - 1)]
    while todo:
        first, last = todo.pop()
        far, at = 0.0, None
        for i in range(first + 1, last):
            off = squared_distance_to_segment(points[i], points[first], points[last])
            if off > far:
                far, at = off, i
        if far > ABOUT_600_METRES_IN_DEGREES**2:
            keep.add(at)
            todo += [(first, at), (at, last)]
    return [points[i] for i in sorted(keep)]


def in_file_units(degrees):
    return round(degrees / 180 * UNITS_IN_HALF_A_TURN)


def pack(groups):
    out, last_east, last_north = bytearray(), 0, 0
    for group, fewest_points in groups:
        group = [line for line in map(thinned_by_douglas_and_peucker, group) if len(line) >= fewest_points]
        print(len(group), "lines,", sum(map(len, group)), "points")
        count(len(group), out)
        for line in group:
            count(len(line), out)
            for lon, lat, *_ in line:
                east, north = in_file_units(lon), in_file_units(lat)
                step(east - last_east, out)
                step(north - last_north, out)
                last_east, last_north = east, north
    return out


def shapes(source):
    land = [
        ring for name in ("land", "minor_islands") for f in features(source, name) for ring in lines(f["geometry"])
    ]
    lakes = [
        ring
        for f in features(source, "lakes")
        if f["properties"]["scalerank"] <= LARGEST_LAKES
        for ring in lines(f["geometry"])
    ]
    borders, disputed = [], []
    for f in features(source, "admin_0_boundary_lines_land"):
        is_agreed = f["properties"]["FEATURECLA"].startswith("International boundary")
        (borders if is_agreed else disputed).extend(lines(f["geometry"]))
    return [
        (land, FEWEST_POINTS_OF_A_RING),
        (lakes, FEWEST_POINTS_OF_A_RING),
        (borders, FEWEST_POINTS_OF_A_LINE),
        (disputed, FEWEST_POINTS_OF_A_LINE),
    ]


def without_marks_nobody_sees(name):
    return name.replace(LEFT_TO_RIGHT_MARK, "")


def towns_with_the_most_important_first(source):
    towns = [f["properties"] for f in features(source, "populated_places_simple")]
    return sorted(towns, key=lambda town: (town["scalerank"], -town["pop_max"]))


def main():
    parser = argparse.ArgumentParser(
        description="Makes the map that is built into the app out of Natural Earth's files (public domain)."
    )
    parser.add_argument("source", help=f"folder with {FILES} from {NATURAL_EARTH}")
    parser.add_argument("out", help="assets/map")
    paths = parser.parse_args()
    with open(f"{paths.out}/shapes.bin", "wb") as file:
        file.write(pack(shapes(paths.source)))
    towns = towns_with_the_most_important_first(paths.source)
    with open(f"{paths.out}/towns.tsv", "w") as file:
        for town in towns:
            place = f"{town['longitude']:.3f}\t{town['latitude']:.3f}"
            file.write(f"{without_marks_nobody_sees(town['name'])}\t{place}\t{town['scalerank']}\n")
    print(len(towns), "towns")


if __name__ == "__main__":
    main()
