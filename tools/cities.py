"""Packs the list of towns, which the app names a location from.

Usage: python3 tools/cities.py tools/cities.tsv assets/cities.bin

The first line of the list, cut down from GeoNames, holds time zones. Every other line is
`name, country, latitude × 100, longitude × 100, zone number`, split by tabs.

The packed file starts with two lines of text split by tabs: the time zones, and the names of all
towns. Then come groups of towns that share a zone and a country: the number of the zone, two letters
for the country, the count of towns, and for each how far it is from the one before, north and east.
"""

import sys
from itertools import groupby

from packed import count, step

SOURCE, OUT = sys.argv[1:3]
with open(SOURCE) as file:
    zones, *lines = file.read().splitlines()
towns = [line.split("\t") for line in lines]
towns = [(int(zone), country, int(lat), int(lon), name) for name, country, lat, lon, zone in towns]
# Close ones after each other, in bands of a degree, so that the steps are small.
towns.sort(key=lambda t: (t[0], t[1], t[2] // 100, t[3]))

out = bytearray(f"{zones}\n{chr(9).join(t[4] for t in towns)}\n".encode())
north = east = 0
for (zone, country), group in groupby(towns, key=lambda t: t[:2]):
    group = list(group)
    count(zone, out)
    out += country.encode()
    count(len(group), out)
    for _, _, lat, lon, _ in group:
        step(lat - north, out)
        step(lon - east, out)
        north, east = lat, lon
with open(OUT, "wb") as file:
    file.write(out)
print(len(towns), "towns,", len(out), "bytes")
