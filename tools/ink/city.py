import math
import pathlib
import random
import sys
import tempfile

import bpy
import numpy as np
import OpenEXR
from mathutils import Vector

USAGE = "city.py <folder for the city_*.npz of draw.py>, needs Blender's bpy, numpy, OpenEXR"
WALL, ROOF, FRAME, GLASS, TRIM, STONE, DOOR, LIT = range(8)
ROAD, PAVEMENT, FIRST_HILL = 9, 10, 11
GROUND_THING, LAMP_THING, WIRE_THING, HILL_THING = 900, 950, 970, 980
PALETTES = {
    "clear": {
        "walls": ["#EFE3CB", "#E6CFB0", "#DDBFA4", "#F1EADB", "#D9D6C6", "#C9CFC4", "#E9D9A8"],
        "roofs": ["#B5654A", "#A65B46", "#8A8C93", "#C07A58"],
        "doors": ["#4E6B62", "#8A4B3C", "#3F566B"],
        "hills": ["#A9B8A4", "#B9C6BC", "#CBD5D0"],
        "glass": "#5F7F8C",
        "trim": "#F6F0E0",
        "stone": "#D6CBB5",
        "pavement": "#D8D0C0",
        "road": "#B9B4AC",
        "lit": "#5F7F8C",
    },
    "rain": {
        "walls": ["#C3C1B7", "#B9AFA2", "#A9A8A3", "#CBC8BD", "#9FA8A8", "#B4B0A2"],
        "roofs": ["#7C5A50", "#6B625F", "#5E666E", "#84635A"],
        "doors": ["#3E544E", "#6A443B", "#344655"],
        "hills": ["#7F8C8C", "#8E999B", "#9DA7AA"],
        "glass": "#3F525C",
        "trim": "#D5D3C9",
        "stone": "#A8A59B",
        "pavement": "#9BA0A0",
        "road": "#7F878B",
        "lit": "#E9C77B",
    },
    "night": {
        "walls": ["#3A4763", "#34405A", "#414D69", "#2F3B55", "#3D4A60"],
        "roofs": ["#252E45", "#212A40", "#2B3349"],
        "doors": ["#1D2538"],
        "hills": ["#2A3550", "#2F3B58", "#354262"],
        "glass": "#1A2236",
        "trim": "#4C5975",
        "stone": "#333F58",
        "pavement": "#2A344C",
        "road": "#222B42",
        "lit": "#F2CB78",
    },
}
WIDE_AND_TALL = (2160, 2880)
SHARE_OF_LIT_WINDOWS = {"clear": 0, "rain": 0.16, "night": 0.30}


def link(thing):
    bpy.context.scene.collection.objects.link(thing)
    return thing


def linear(color):
    parts = [int(color[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in parts) + (1,)


class Mesh:
    def __init__(self):
        self.corners, self.faces, self.materials = [], [], []

    def face(self, corners, material):
        first = len(self.corners)
        self.corners += corners
        self.faces.append(tuple(range(first, first + len(corners))))
        self.materials.append(material)

    def box(self, low, high, material, top=None):
        (x0, y0, z0), (x1, y1, z1) = low, high
        foot = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)]
        corners = foot + [(x, y, z1) for x, y, _ in foot]
        above = material if top is None else top
        sides = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
        for face, its in [((0, 3, 2, 1), material), ((4, 5, 6, 7), above)] + [(side, material) for side in sides]:
            self.face([corners[i] for i in face], its)

    def put(self, materials, place, turn, thing):
        mesh = bpy.data.meshes.new("part")
        mesh.from_pydata(self.corners, [], self.faces)
        for material in materials:
            mesh.materials.append(material)
        mesh.polygons.foreach_set("material_index", self.materials)
        mesh.update()
        whole = link(bpy.data.objects.new("part", mesh))
        whole.location, whole.rotation_euler.z, whole.pass_index = place, turn, thing


class House:
    def __init__(self, chance, wide, deep, floors, roof, has_a_shop, lit):
        self.chance, self.wide, self.deep, self.floors, self.lit = chance, wide, deep, floors, lit
        self.mesh = Mesh()
        self.first_floor = 3.6 if has_a_shop else 3.2
        self.height = self.first_floor + 3.0 * floors
        self.columns = max(2, round(wide / 1.9))
        self.mesh.box((0, 0, 0), (wide, deep, self.height), WALL)
        self.windows()
        if has_a_shop:
            self.shop()
        else:
            self.ground_floor()
        self.eaves()
        {"gable": self.gable, "mansard": self.mansard, "pitch": self.pitch}[roof]()
        self.chimneys(roof)

    def glass(self):
        return LIT if self.chance.random() < self.lit else GLASS

    def middle_of(self, column):
        return self.wide / self.columns * (column + 0.5)

    def windows(self):
        box, half = self.mesh.box, 0.52
        for floor in range(self.floors):
            for column in range(self.columns):
                x, z = self.middle_of(column), self.first_floor + 3.0 * floor + 0.55
                tall = 1.75 - 0.12 * floor
                box((x - half - 0.10, -0.07, z - 0.10), (x + half + 0.10, 0.02, z + tall + 0.10), FRAME)
                box((x - half, -0.085, z), (x + half, 0.0, z + tall), self.glass())
                box((x - 0.03, -0.11, z), (x + 0.03, -0.05, z + tall), FRAME)
                box((x - half, -0.11, z + tall * 0.62), (x + half, -0.05, z + tall * 0.62 + 0.06), FRAME)
                box((x - half - 0.18, -0.24, z - 0.2), (x + half + 0.18, 0, z - 0.09), TRIM)

    def shop(self):
        box, wide = self.mesh.box, self.wide
        box((0.35, -0.08, 0.45), (wide * 0.66, 0, 2.75), self.glass())
        box((0.2, -0.3, 2.85), (wide - 0.2, 0, 3.35), TRIM)
        box((wide * 0.74, -0.08, 0), (wide * 0.74 + 1.05, 0, 2.6), DOOR)
        for bar in (1, 2):
            x = 0.35 + (wide * 0.66 - 0.35) * bar / 3
            box((x - 0.04, -0.12, 0.45), (x + 0.04, -0.04, 2.75), FRAME)

    def ground_floor(self):
        box, door = self.mesh.box, self.chance.randrange(self.columns)
        for column in range(self.columns):
            x = self.middle_of(column)
            if column == door:
                box((x - 0.65, -0.1, 0), (x + 0.65, 0, 2.75), FRAME)
                box((x - 0.5, -0.13, 0), (x + 0.5, 0, 2.2), DOOR)
                box((x - 0.8, -0.5, -0.1), (x + 0.8, 0, 0.18), STONE)
            else:
                box((x - 0.62, -0.07, 0.85), (x + 0.62, 0, 2.65), FRAME)
                box((x - 0.52, -0.09, 0.95), (x + 0.52, 0, 2.55), self.glass())
                box((x - 0.03, -0.12, 0.95), (x + 0.03, 0, 2.55), FRAME)

    def eaves(self):
        box, wide, low, high = self.mesh.box, self.wide, self.first_floor, self.height
        box((-0.02, -0.12, low - 0.02), (wide + 0.02, 0.02, low + 0.12), TRIM)
        box((-0.05, -0.32, high - 0.22), (wide + 0.05, 0.05, high + 0.02), TRIM)

    def gable(self):
        face, box, wide, deep, foot = self.mesh.face, self.mesh.box, self.wide, self.deep, self.height
        rise = wide * 0.62
        top = foot + rise
        face([(0, 0, foot), (wide, 0, foot), (wide / 2, 0, top)], WALL)
        face([(0, deep, foot), (wide / 2, deep, top), (wide, deep, foot)], WALL)
        for edge, is_left in ((-0.2, True), (wide + 0.2, False)):
            ends = [(edge, foot - 0.18), (wide / 2, top + 0.08)]
            above = [(x, -0.25, z) for x, z in ends] + [(x, deep, z) for x, z in reversed(ends)]
            below = [(x, y, z - 0.2) for x, y, z in above]
            face(above if is_left else above[::-1], ROOF)
            face(below[::-1] if is_left else below, ROOF)
            face([above[0], below[0], below[1], above[1]], TRIM)
        x, z = wide / 2, foot + rise * 0.22
        box((x - 0.42, -0.07, z), (x + 0.42, 0, z + 1.2), FRAME)
        box((x - 0.33, -0.09, z + 0.08), (x + 0.33, 0, z + 1.12), self.glass())

    def mansard(self):
        face, wide, deep, foot = self.mesh.face, self.wide, self.deep, self.height
        top, front, back = foot + 2.7, 1.25, deep - 1.25
        self.slope([(-0.3, foot), (front, top)])
        self.slope([(front, top), (back, top)])
        self.slope([(back, top), (deep, foot)])
        for x, is_right in ((0, False), (wide, True)):
            side = [(x, 0, foot), (x, front, top), (x, back, top), (x, deep, foot)]
            face(side if is_right else side[::-1], WALL)
        self.dormers(self.columns, 1.6, 1.7)

    def pitch(self):
        face, wide, deep, foot = self.mesh.face, self.wide, self.deep, self.height
        top = foot + min(3.0, deep * 0.3)
        self.slope([(-0.3, foot), (deep / 2, top)])
        self.slope([(deep / 2, top), (deep, foot)])
        for x, is_right in ((0, False), (wide, True)):
            side = [(x, 0, foot), (x, deep / 2, top), (x, deep, foot)]
            face(side if is_right else side[::-1], WALL)
        self.dormers(max(1, self.columns - 1), 3.2, 3.3)

    def slope(self, ends):
        (y0, z0), (y1, z1) = ends
        left, right = -0.1, self.wide + 0.1
        self.mesh.face([(left, y0, z0), (right, y0, z0), (right, y1, z1), (left, y1, z1)], ROOF)

    def dormers(self, count, deep, deep_of_the_lid):
        box, z, y = self.mesh.box, self.height, 0.15
        for i in range(count):
            x = self.wide * (i + 0.5) / count
            box((x - 0.6, y, z + 0.35), (x + 0.6, y + deep, z + 1.95), WALL, ROOF)
            box((x - 0.42, y - 0.05, z + 0.5), (x + 0.42, y, z + 1.75), self.glass())
            box((x - 0.03, y - 0.08, z + 0.5), (x + 0.03, y, z + 1.75), FRAME)
            box((x - 0.75, y - 0.2, z + 1.95), (x + 0.75, y + deep_of_the_lid, z + 2.1), ROOF)

    def chimneys(self, roof):
        box, chance = self.mesh.box, self.chance
        for _ in range(chance.choice((1, 1, 2))):
            x, y = chance.choice((0.5, self.wide - 0.9)), self.deep * chance.uniform(0.3, 0.6)
            top = self.height + (self.wide * 0.62 if roof == "gable" else 2.9) + chance.uniform(0.3, 1.1)
            box((x - 0.4, y - 0.3, self.height - 1), (x + 0.4, y + 0.3, top), STONE)
            box((x - 0.48, y - 0.38, top - 0.2), (x + 0.48, y + 0.38, top), TRIM)
            for pot in (x - 0.2, x + 0.2):
                box((pot - 0.1, y - 0.1, top), (pot + 0.1, y + 0.1, top + 0.45), DOOR)


def tower():
    mesh, half = Mesh(), 2.8
    mesh.box((-half, -half, 0), (half, half, 25), STONE)
    for z in (8, 16, 24.6):
        mesh.box((-half - 0.25, -half - 0.25, z), (half + 0.25, half + 0.25, z + 0.45), TRIM)
    for cos, sin in ((1, 0), (0, 1), (-1, 0), (0, -1)):

        def side(corners, material):
            mesh.face([(x * cos - y * sin, x * sin + y * cos, z) for x, y, z in corners], material)

        front = -half - 0.05
        for x in (-1.1, 1.1):
            arch = [(x - 0.55, 17.8), (x + 0.55, 17.8), (x + 0.55, 22.4), (x, 23.3), (x - 0.55, 22.4)]
            side([(x, front, z) for x, z in arch], GLASS)
        turns = [step * math.pi / 12 for step in range(24)]
        side([(1.15 * math.cos(t), front - 0.01, 12.4 + 1.15 * math.sin(t)) for t in turns], FRAME)
        wide = half + 0.1
        side([(-wide, -wide, 25.05), (wide, -wide, 25.05), (1.3, -1.3, 30), (-1.3, -1.3, 30)], ROOF)
        side([(-1.3, -1.3, 30), (1.3, -1.3, 30), (1.3, -1.3, 32.4), (-1.3, -1.3, 32.4)], STONE)
        side([(-1.6, -1.6, 32.4), (1.6, -1.6, 32.4), (0, 0, 41)], ROOF)
    mesh.box((-0.05, -0.05, 40.5), (0.05, 0.05, 43), DOOR)
    return mesh


class City:
    SEED = {"street": 12, "roofs": 21}

    def __init__(self, light, view):
        self.palette, self.lit = PALETTES[light], SHARE_OF_LIT_WINDOWS[light]
        self.chance = random.Random(self.SEED[view])
        self.known_materials, self.houses = {}, 0
        {"street": self.street, "roofs": self.roofs}[view]()

    def material(self, color, number):
        if (color, number) not in self.known_materials:
            material = bpy.data.materials.new("flat")
            material.use_nodes = True
            nodes = material.node_tree.nodes
            nodes.clear()
            surface, output = nodes.new("ShaderNodeBsdfPrincipled"), nodes.new("ShaderNodeOutputMaterial")
            surface.inputs["Base Color"].default_value = linear(color)
            surface.inputs["Roughness"].default_value = 1
            surface.inputs["Specular IOR Level"].default_value = 0
            material.node_tree.links.new(surface.outputs[0], output.inputs[0])
            material.pass_index = number
            self.known_materials[color, number] = material
        return self.known_materials[color, number]

    def put(self, mesh, x, y, turn, z=0):
        palette, pick = self.palette, self.chance.choice
        self.houses += 1
        wall, roof = pick(palette["walls"]), pick(palette["roofs"])
        door = pick(palette["doors"])
        trim, glass, stone, lit = (palette[name] for name in ("trim", "glass", "stone", "lit"))
        colors = [wall, roof, trim, glass, trim, stone, door, lit]
        materials = [self.material(color, i + 1) for i, color in enumerate(colors)]
        mesh.put(materials, (x, y, z), turn, self.houses)

    def ground(self, low, high):
        ground = Mesh()
        ground.box(low, high, 0)
        ground.put([self.material(self.palette["road"], ROAD)], (0, 0, 0), 0, GROUND_THING)

    def street(self):
        def bend(y):
            return 0.0012 * max(0, y - 10) ** 2

        pick, iron = self.chance.choice, self.material(self.palette["doors"][-1], DOOR + 1)
        for is_right in (False, True):
            y = -4 if is_right else -9
            while y < 118:
                wide, floors = pick((5.2, 5.8, 6.6, 7.4)), pick((2, 3, 3, 4))
                roof, has_a_shop = pick(("gable", "gable", "mansard", "pitch")), self.chance.random() < 0.4
                house = House(self.chance, wide, 9, floors, roof, has_a_shop, self.lit)
                if is_right:
                    self.put(house.mesh, 5.4 - bend(y), y + wide, -math.pi / 2)
                else:
                    self.put(house.mesh, -5.4 - bend(y), y, math.pi / 2)
                y += wide + 0.02
        self.put(tower(), -13.5, 104, 0.1)
        self.ground((-60, -30, -0.4), (60, 260, -0.16))
        for side, left, right in ((-1, -5.5, -3.7), (1, 3.7, 5.5)):
            pavement = Mesh()
            for slab in range(60):
                y = -12 + slab * 2.4
                pavement.box((left - bend(y), y, -0.3), (right - bend(y), y + 2.4, 0), 0)
            stone = self.material(self.palette["pavement"], PAVEMENT)
            pavement.put([stone], (0, 0, 0), 0, GROUND_THING + 1 + side)
        for i in range(6):
            y, x = 4 + i * 17, 3.95 if i % 2 else -3.95
            lamp = Mesh()
            for half, low, high, part in ((0.05, 0, 4.6, 0), (0.12, 0, 0.8, 0), (0.24, 4.6, 5.2, 1), (0.3, 5.2, 5.28, 0)):
                lamp.box((-half, -half, low), (half, half, high), part)
            light = self.material(self.palette["lit"], LIT + 1)
            lamp.put([iron, light], (x - bend(y), y, 0), 0, LAMP_THING + i)
        for i in range(7):
            y, pieces, wire = 6 + i * 15, 72, Mesh()
            heights = [9.1 - 0.9 * (1 - (2 * j / pieces - 1) ** 2) for j in range(pieces + 1)]
            for j in range(pieces):
                left, right = (-5.4 + 10.8 * end / pieces for end in (j, j + 1))
                low, high = sorted(heights[j : j + 2])
                wire.box((left, -0.03, low - 0.01), (right, 0.03, high + 0.06), 0)
            wire.put([iron], (-bend(y), y, 0), 0, WIRE_THING + i)

    def roofs(self):
        chance = random.Random(33)
        for row in range(15):
            y, z, x = 6 + row * 17, max(0, row - 4) * 1.5, -24 - row * 7 + chance.uniform(-4, 4)
            while x < 26 + row * 7:
                wide, floors = chance.choice((5.2, 6, 6.8, 7.6)), chance.choice((2, 2, 3, 3, 4))
                roof = chance.choice(("gable", "mansard", "pitch", "gable"))
                house = House(chance, wide, 10, floors, roof, False, self.lit)
                self.put(house.mesh, x, y, chance.uniform(-0.03, 0.03) + 0.10 * math.sin(row), z)
                x += wide + chance.choice((0, 0, 0, 0, 3.5))
        self.put(tower(), 13, 88, 0.3, 5)
        self.put(tower(), -34, 190, 0.2, 14)
        self.ground((-300, -50, -0.4), (300, 50, -0.02))
        for j, color in enumerate(self.palette["hills"]):
            hill, y = Mesh(), 330 + j * 150
            ridge = [
                (x, 34 + j * 20 + (18 + 8 * j) * (math.sin(x / 95 + j * 2) + 0.5 * math.sin(x / 41 + j)))
                for x in np.linspace(-700, 700, 90)
            ]
            for (left, up_left), (right, up_right) in zip(ridge, ridge[1:]):
                hill.face([(left, y, -5), (right, y, -5), (right, y, up_right), (left, y, up_left)], 0)
            hill.put([self.material(color, FIRST_HILL + j)], (0, 0, 0), 0, HILL_THING + j)


def camera_and_sun(view, light):
    at, towards, lens = {
        "street": ((0.7, -9.5, 1.75), (-0.6, 22, 6.6), 30),
        "roofs": ((0, -20, 33), (1.5, 60, 15.5), 33),
    }[view]
    camera = link(bpy.data.objects.new("camera", bpy.data.cameras.new("camera")))
    camera.location = at
    camera.rotation_euler = (Vector(towards) - camera.location).to_track_quat("-Z", "Y").to_euler()
    camera.data.lens, camera.data.sensor_fit, camera.data.sensor_height = lens, "VERTICAL", 36
    camera.data.clip_end = 2000
    bpy.context.scene.camera = camera
    shines = {
        ("street", False): (0.62, 0.30, -0.62),
        ("street", True): (-0.55, 0.5, -0.7),
        ("roofs", False): (0.70, 0.42, -0.62),
        ("roofs", True): (-0.6, 0.5, -0.6),
    }[view, light == "night"]
    sun = link(bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN")))
    sun.data.energy, sun.data.angle = 3.14159, math.radians(0.3)
    sun.rotation_euler = Vector(shines).to_track_quat("-Z", "Y").to_euler()


def empty_scene(size):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new("dark")
    scene.world.use_nodes = True
    nodes = scene.world.node_tree.nodes
    background = nodes.get("Background") or nodes.new("ShaderNodeBackground")
    output = nodes.get("World Output") or nodes.new("ShaderNodeOutputWorld")
    scene.world.node_tree.links.new(background.outputs[0], output.inputs[0])
    background.inputs[1].default_value = 0
    render, cycles, layer = scene.render, scene.cycles, scene.view_layers[0]
    render.engine, render.film_transparent = "CYCLES", True
    render.resolution_x, render.resolution_y = size
    render.resolution_percentage = 100
    scene.view_settings.view_transform = "Standard"
    cycles.device, cycles.samples, cycles.max_bounces = "CPU", 9, 0
    cycles.use_denoising = cycles.use_adaptive_sampling = False
    cycles.caustics_reflective = cycles.caustics_refractive = False
    cycles.pixel_filter_type, cycles.filter_width = "BOX", 0.01
    for name in ("z", "normal", "object_index", "material_index", "diffuse_direct"):
        setattr(layer, f"use_pass_{name}", True)
    picture = render.image_settings
    picture.media_type, picture.file_format = "MULTI_LAYER_IMAGE", "OPEN_EXR_MULTILAYER"
    picture.color_depth = "32"
    return scene


def rendered(scene):
    with tempfile.TemporaryDirectory() as folder:
        scene.render.filepath = f"{folder}/passes.exr"
        bpy.ops.render.render(write_still=True)
        file = OpenEXR.File(scene.render.filepath, separate_channels=True)
        channels = {name: np.array(c.pixels) for i in range(len(file.parts)) for name, c in file.channels(i).items()}

    def one(ends_with):
        return next(pixels for name, pixels in channels.items() if name.endswith(ends_with))

    return {
        "z": one("Depth.Z").astype("f4"),
        "ob": np.rint(one("Object Index.X")).astype("i4"),
        "ma": np.rint(one("Material Index.X")).astype("i4"),
        "n": np.stack([one(f"Normal.{axis}") for axis in "XYZ"], -1).astype("f2"),
        "di": one("Diffuse Direct.G").astype("f2"),
    }


def main():
    if len(sys.argv) != 2:
        sys.exit(USAGE)
    target = pathlib.Path(sys.argv[1])
    target.mkdir(parents=True, exist_ok=True)
    for view, light in (("street", "clear"), ("street", "rain"), ("street", "night"), ("roofs", "clear")):
        scene = empty_scene(WIDE_AND_TALL)
        City(light, view)
        camera_and_sun(view, light)
        np.savez_compressed(target / f"city_{view}_{light}.npz", **rendered(scene))


if __name__ == "__main__":
    main()
