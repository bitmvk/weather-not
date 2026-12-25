import argparse
from itertools import groupby
from typing import NamedTuple

from packed import count, step


class Town(NamedTuple):
    zone: int
    country: str
    hundredths_north: int
    hundredths_east: int
    name: str

    @staticmethod
    def read(line):
        name, country, north, east, zone = line.split("\t")
        return Town(int(zone), country, int(north), int(east), name)

    def zone_and_country(self):
        return self.zone, self.country

    def place_in_file_with_short_steps(self):
        one_degree_band = self.hundredths_north // 100
        return *self.zone_and_country(), one_degree_band, self.hundredths_east


def pack(zones, towns):
    names = "\t".join(town.name for town in towns)
    out = bytearray(f"{zones}\n{names}\n".encode())
    north = east = 0
    for (zone, country), group in groupby(towns, key=Town.zone_and_country):
        group = list(group)
        count(zone, out)
        out += country.encode()
        count(len(group), out)
        for town in group:
            step(town.hundredths_north - north, out)
            step(town.hundredths_east - east, out)
            north, east = town.hundredths_north, town.hundredths_east
    return out


def main():
    parser = argparse.ArgumentParser(description="Packs the list of towns, which the app names a location from.")
    parser.add_argument("source", help="tools/cities.tsv, cut down from GeoNames")
    parser.add_argument("out", help="assets/cities.bin")
    paths = parser.parse_args()
    with open(paths.source) as file:
        zones, *lines = file.read().splitlines()
    towns = sorted(map(Town.read, lines), key=Town.place_in_file_with_short_steps)
    out = pack(zones, towns)
    with open(paths.out, "wb") as file:
        file.write(out)
    print(len(towns), "towns,", len(out), "bytes")


if __name__ == "__main__":
    main()
