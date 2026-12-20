"""Build the watermill example from solids. Python 3.10+, standard library.
Run from the root with a new destination to experiment with the plan.
Coordinates are metres, Z is up and primitive transforms use degrees.
"""

from math import cos, sin, tau, degrees, radians
from pathlib import Path
import argparse
import json
import random

EYE = [3.41, -7.814, 1.368]
HUB = (1.01, 1.12, 1.33)
RIM = 1.53
G = 9.81
CROWNS = []
rng = random.Random(91951)
rand = rng.uniform


def fmt(value):
    if isinstance(value, float):
        return round(value, 5) or 0
    if isinstance(value, (tuple, list)):
        return [fmt(x) for x in value]
    if isinstance(value, dict):
        return {k: fmt(v) for k, v in value.items()}
    return value


def skin(color, roughness, pattern, scale, bump, **extra):
    return dict(
        color=color,
        roughness=roughness,
        smooth=48,
        detail=dict(pattern=pattern, scale=scale, bump=bump, **extra),
    )


def weathered(color, scale, axis):
    return skin(
        color,
        0.57,
        "root",
        scale,
        0.163,
        contrast=0.663,
        variation=0.182,
        axis=axis,
        grain=0.68,
        deposit=dict(
            color="484724", roughness=0.87, scale=3.12, coverage=0.28, slope=0.8, bump=0.12
        ),
    )


def water(pool):
    velocity = [-0.12, -0.77, 0] if pool else [0, -0.93, -2.9]
    return dict(
        skin(
            "467c83" if pool else "9acdd4",
            0.092,
            "current",
            2.58 if pool else 8.73,
            0.121 if pool else 0.149,
            contrast=0.39,
            variation=0.063,
            tint="b6dbd3",
            axis=[0, 0, 1] if pool else [0, -1, 0.2],
            flow=dict(
                velocity=velocity,
                streaks=0.53 if pool else 0.8,
                foam=0.263 if pool else 0.591,
                color="e8fbff",
            ),
        ),
        coat=dict(weight=0.27, roughness=0.11),
        transmission=dict(
            ior=1.333,
            amount=0.83 if pool else 0.67,
            attenuation="2d6c6d",
            distance=0.772 if pool else 0.31,
            thickness=0.42 if pool else 0.049,
            scatter="457984",
        ),
    )


MATERIALS = {
    "Spring": water(True),
    "Falls": water(False),
    "Spray": dict(color="bfdee6", roughness=0.28, smooth=70),
    "Bark": weathered("5a3020", 6.32, [0.08, 0.03, 1]),
    "Cedar": weathered("86512c", 7.13, [1, 0.04, 0.08]),
    "Plank": skin(
        "72472d",
        0.51,
        "bark",
        6.132,
        0.133,
        contrast=0.62,
        grain=0.61,
        axis=[0.124, 0.019, 1],
        variation=0.162,
    ),
    "Brace": skin("45251a", 0.63, "bark", 6.0, 0.109, axis=[1, 0, 0], grain=0.63),
    "Iron": dict(skin("354042", 0.35, "oxide", 3.0, 0.063, tint="904528"), metal=0.8),
    "Brass": dict(
        skin("e49e43", 0.29, "oxide", 6.1, 0.043, tint="268679", grain=0.58),
        metal=0.86,
        coat=dict(weight=0.36, roughness=0.18),
    ),
    "Slate": skin(
        "2b4549",
        0.562,
        "stone",
        5.52,
        0.117,
        grain=0.633,
        variation=0.14,
        tint="85928b",
        contrast=0.61,
    ),
    "Rock": skin(
        "706153",
        0.62,
        "stone",
        3.61,
        0.184,
        grain=0.72,
        contrast=0.56,
        deposit=dict(
            color="535727", roughness=0.88, scale=4.34, slope=0.8, coverage=0.42, bump=0.27
        ),
    ),
    "Moss": dict(
        skin(
            "4e5726",
            0.92,
            "moss",
            9.34,
            0.276,
            contrast=0.51,
            grain=0.64,
            variation=0.124,
            tint="a99c42",
        ),
        sheen="929333",
    ),
    "Fern": dict(skin("778126", 0.53, "foliage", 12.62, 0.14, variation=0.14), sheen="957e2c"),
    "Amber": dict(
        skin("f18a13", 0.49, "foliage", 10.1, 0.112, tint="bd2808", contrast=0.44),
        sheen="cd590e",
        emission=[0.069, 0.019, 0.003],
    ),
    "Maple": dict(skin("ba3410", 0.57, "foliage", 9.43, 0.167, tint="ff9e13"), sheen="bf2e0a"),
    "Spore": dict(color="efb351", roughness=0.63, emission=[5.62, 1.85, 0.27]),
    "Glow": dict(color="331c0c", roughness=0.37, emission=[1.326, 0.454, 0.066]),
    "Light": dict(color="ffe29d", roughness=0.35, emission=[14.15, 5.26, 0.64]),
}
world = dict(v=1, seed=254, chunk=8, view=EYE, far=70, prototypes=[], place=[])


class Group:
    """One named prototype, referenced by one or more placements."""

    def __init__(self, name, shared=False):
        self.name = name
        self.parts = []
        self.materials = []
        world["prototypes"].append(
            dict(id=name, model=dict(v=1, parts=self.parts), look=dict(materials=self.materials))
        )
        if not shared:
            self.place((0, 0, 0))

    def place(self, pos, yaw=0, scale=1):
        obj = dict(id=self.name, at=pos)
        if yaw:
            obj["yaw"] = yaw
        if scale != 1:
            obj["scale"] = scale
        world["place"].append(obj)

    def add(self, mat, shape, pos=None, rotate=None, scale=None):
        if not any(m["name"] == mat for m in self.materials):
            self.materials.append(dict(name=mat, parts=[mat + "_*"], **MATERIALS[mat]))
        part = dict(id=mat + "_" + str(len(self.parts)), shape=shape)
        ops = [{op: x} for op, x in [("scale", scale), ("rotate", rotate), ("move", pos)] if x]
        if ops:
            part["ops"] = ops
        self.parts.append(part)
        assert len(self.parts) <= 256, self.name

    def box(self, mat, pos, size, angles=None):
        self.add(mat, dict(box=size), pos, angles)

    def rock(self, mat, pos, radii, angles=None, level=1):
        self.add(mat, dict(icosphere=dict(radius=1, level=level)), pos, angles, radii)

    def tube(self, mat, points, steps=3, rough=0.12, sides=12):
        self.add(
            mat,
            dict(
                sweep=dict(
                    path=points,
                    segments=sides,
                    steps=steps,
                    fluting=rough,
                    phase=rand(0, tau),
                    limit_bends=True,
                )
            ),
        )

    def drum(self, mat, pos, radius, length, sides=24):
        self.add(
            mat, dict(cylinder=dict(radius=radius, height=length, segments=sides)), pos, (90, 0, 0)
        )


def wheel():
    x, y, z = HUB

    def polar(theta, radius, depth):
        return x + radius * cos(theta), y + depth, z + radius * sin(theta)

    rim = Group("Millwheel")
    pegs = Group("Fasteners")
    for s in (-1, 1):
        for mat, r, w, h, offset in [
            ("Cedar", RIM, 0.192, 0.142, 0.382),
            ("Iron", RIM - 0.116, 0.106, 0.012, 0.456),
            ("Brass", RIM - 0.031, 0.016, 0.018, 0.456),
            ("Brass", RIM - 0.17, 0.013, 0.018, 0.456),
        ]:
            section = [(r - w, -h / 2), (r, -h / 2), (r, h / 2), (r - w, h / 2)]
            rim.add(
                mat,
                dict(lathe=dict(section=section, segments=80)),
                (x, y + s * offset, z),
                (90, 0, 0),
            )
        for i in range(10):
            a = tau * i / 10 + 0.138
            rim.box("Cedar", polar(a, 0.82, s * 0.367), (1.338, 0.109, 0.114), (0, -degrees(a), 0))
            rim.box("Iron", polar(a, 0.382, s * 0.427), (0.144, 0.036, 0.137), (0, -degrees(a), 0))
            pegs.drum("Brass", polar(a, 0.382, s * 0.454), 0.027, 0.028, 8)
            pegs.drum("Brass", polar(a, RIM - 0.109, s * 0.48), 0.032, 0.046, 8)
    for i in range(30):
        a = tau * i / 30 + 0.138
        rim.box("Plank", polar(a, RIM - 0.041, 0), (0.251, 0.706, 0.042), (0, 9 - degrees(a), 0))
        rim.box("Cedar", polar(a, RIM - 0.151, 0), (0.045, 0.708, 0.239), (0, -degrees(a), 0))
        if i % 3:
            pegs.drum("Brass", polar(a, RIM - 0.102, -0.471), 0.017, 0.031, 8)
        pegs.box("Brass", polar(a, RIM - 0.069, -0.46), (0.038, 0.012, 0.014), (0, -degrees(a), 0))
    rim.drum("Plank", HUB, 0.29, 1.042)
    rim.drum("Iron", HUB, 0.23, 1.117)
    rim.drum("Brass", HUB, 0.19, 1.184)
    rim.drum("Brace", (x, y + 0.526, z), 0.104, 3.617)
    for i in range(9):
        pegs.drum("Iron", polar(tau * i / 9, 0.148, -0.61), 0.021, 0.04, 8)
    support = Group("Bearing")
    support.box("Plank", (x, 0.187, 0.624), (0.265, 0.356, 1.763))
    support.box("Cedar", (x, 0.187, 1.136), (0.82, 0.437, 0.152))
    for dx in [-1, 1]:
        support.box("Brace", (x + dx * 0.29, 0.19, 0.516), (0.139, 0.21, 1.225), (0, -dx * 25, 0))
    for h in (0.28, 0.95, 1.4):
        support.box("Iron", (x, 0.187, h), (0.288, 0.379, 0.079))
        pegs.drum("Brass", (x, -0.016, h), 0.028, 0.051, 8)
    support.drum("Iron", (x, -0.012, z), 0.183, 0.148)
    support.drum("Brass", (x, -0.089, z), 0.131, 0.037)
    support.drum("Iron", (x, -0.116, z), 0.076, 0.042, 8)


def cottage():
    wall = Group("Mill")
    wall.box("Slate", (2.31, 4.1, 0.283), (6.2, 3.42, 1.16))
    for j in range(2):
        for i in range(11):
            wall.box(
                "Rock", (-0.5 + i * 0.56 + 0.19 * j, 2.43, j * 0.431 + 0.204), (0.553, 0.28, 0.424)
            )
    wall.box("Brace", (2.36, 4.17, 1.974), (6.1, 3.34, 2.37))
    for i in range(31):
        wall.box("Plank", (-0.637 + i * 0.201, 2.5, 1.978), (0.184, 0.117, 2.38))
    for x in (-0.6, 0.37, 1.34, 2.31, 3.28, 4.25, 5.22):
        wall.box("Cedar", (x, 2.4, 1.92), (0.158, 0.248, 2.48))
    for h in (0.867, 2.937, 3.101):
        wall.box("Brace", (2.308, 2.364, h), (6.248, 0.242, 0.158))
    for x in (0.856, 2.798, 3.768, 4.736):
        wall.box("Glow", (x, 2.395, 2.127), (0.69, 0.07, 1.222))
        for dx in (-0.371, 0, 0.371):
            wall.box("Brace", (x + dx, 2.323, 2.12), (0.065, 0.136, 1.34))
        for h in (1.493, 1.883, 2.308, 2.764):
            wall.box("Brace", (x, 2.328, h), (0.784, 0.136, 0.065))
        wall.box("Cedar", (x, 2.263, 1.463), (0.862, 0.384, 0.072))
    wall.box("Moss", (2.38, 1.987, 3.123), (6.64, 0.456, 0.072))
    roof = Group("Shingles", True)
    for j in range(8):
        roof.box("Slate", (0, j * 0.299, j * 0.192), (0.303, 0.425, 0.087), (28, 0, 0))
        roof.box("Iron", (0.146, j * 0.299, 0.024 + j * 0.192), (0.019, 0.393, 0.085), (28, 0, 0))
    for i in range(22):
        roof.place((-0.863 + i * 0.308, 1.976, 3.094))
    for j in range(3):
        wall.box("Brace", (2.38, 2 + j * 0.156, 3.04 - j * 0.128), (6.728, 0.185, 0.153))
    # A little landing to the right of the water.
    for i in range(14):
        wall.box("Cedar", (3.942, 2.126 - i * 0.218, 1.026), (2.039, 0.213, 0.107))
    for x in (3.0, 4.898):
        for y in (-0.614, 0.602, 1.86):
            wall.box("Plank", (x, y, 0.577), (0.167, 0.157, 2.371))
            wall.box("Iron", (x, y, 1.666), (0.184, 0.172, 0.074))
    wall.box("Brace", (3.949, -0.614, 1.733), (2.112, 0.153, 0.143))


def details():
    """A metal lamp, shutter panels and hardware. Keep dressing independent of the canopy seed."""
    fittings = Group("Details")
    for i in range(12):
        x = -0.788 + i * 0.565
        fittings.box("Cedar", (x, 2.127, 3.012), (0.087, 0.551, 0.119), (21, 0, 0))
        fittings.drum("Brass", (x, 1.841, 2.965), 0.022, 0.028, 8)
    for s in (-1, 1):
        for x in (0.856, 2.798, 3.768, 4.736):
            for h in (1.681, 2.093, 2.522):
                for diagonal in (1, -1):
                    fittings.box(
                        "Brace",
                        (x + s * 0.186, 2.338, h),
                        (0.018, 0.046, 0.518),
                        (0, s * diagonal * 44, 0),
                    )
            fittings.drum("Brass", (x + s * 0.348, 2.058, 1.463), 0.019, 0.034, 8)
    for i in range(40):
        fittings.rock(
            "Moss",
            (-0.81 + i * 0.16, rand(1.838, 1.936), rand(3.076, 3.16)),
            (rand(0.071, 0.192), 0.088, rand(0.023, 0.081)),
            (rand(-33, 33), rand(-12, 12), 0),
        )
    for y in [-0.614, 0.602, 1.86]:
        fittings.box("Brass", (3, y, 1.606), (0.192, 0.182, 0.027))
    # A hanging octagonal lamp with a tapered hood and three bands.
    x, y, z = 3.116, 1.473, 2.297
    fittings.box("Brace", (x, 1.95, 2.891), (0.094, 1.271, 0.11))
    fittings.add(
        "Brass", dict(cylinder=dict(radius=0.014, height=0.341, segments=12)), (x, y, 2.741)
    )
    fittings.add("Light", dict(cylinder=dict(radius=0.104, height=0.349, segments=8)), (x, y, z))
    for i in range(8):
        a = i * tau / 8
        fittings.box("Iron", (x + 0.11 * cos(a), y + 0.11 * sin(a), z), (0.015, 0.015, 0.367))
    for h in (-0.188, 0.044, 0.188):
        fittings.add(
            "Brass", dict(cylinder=dict(radius=0.126, height=0.021, segments=8)), (x, y, z + h)
        )
    fittings.add(
        "Iron",
        dict(cone=dict(radius=0.193, top=0.038, height=0.138, segments=8)),
        (x, y, z + 0.266),
    )
    fittings.add(
        "Brass",
        dict(cone=dict(radius=0.052, top=0.123, height=0.078, segments=8)),
        (x, y, z - 0.237),
    )
    x, y, z = HUB
    fittings.add(
        "Brass",
        dict(torus=dict(major=0.052, minor=0.006, segments=36, rings=8)),
        (x, -0.142, z),
        (90, 0, 0),
    )
    fittings.drum("Brass", (x, -0.149, z), 0.023, 0.024, 8)
    for i in range(10):
        a = tau * i / 10 + 0.138
        for sign in (-1, 1):
            t = a + 0.099 * sign
            fittings.box(
                "Iron",
                (x + 1.204 * cos(t), y - 0.384, z + 1.204 * sin(t)),
                (0.347, 0.082, 0.043),
                (0, -degrees(t) - 35 * sign, 0),
            )
        fittings.drum("Brass", (x + 1.017 * cos(a), y - 0.439, z + 1.017 * sin(a)), 0.021, 0.048, 8)
    for i in range(4):
        fittings.drum("Brass", (1.01, 0.037, 0.435 + i * 0.11), 0.014, 0.078, 8)
    # Ivy along the fascia and around the far side of the wheel.
    ivy = Group("Vines")
    for i in range(7):
        x = -0.914 + i * 0.133 if i < 4 else 3.436 + (i - 4) * 0.189
        h = rand(0.41, 1.584)
        points = []
        for j in range(8):
            pos = (x + 0.081 * sin(1.23 * j + i), 1.786 + rand(-0.043, 0.034), 3.076 - h * j / 7)
            points.append((*pos, 0.013 - j * 0.0011))
            for s in (-1, 1):
                leaf(
                    ivy,
                    rng.choice(("Maple", "Fern", "Fern", "Amber")),
                    pos,
                    rand(0.104, 0.218),
                    (rand(44, 118), rand(29, 78), s * 77 - 94),
                )
        ivy.tube("Bark", points, 2, 0.04, 6)


def foam_group():
    spray = Group("Foam", True)
    for _ in range(16):
        spray.rock(
            "Spray",
            (rand(-0.18, 0.18), rand(-0.077, 0.077), rand(-0.017, 0.018)),
            (rand(0.013, 0.032), rand(0.01, 0.033), rand(0.009, 0.025)),
            level=0,
        )
    return spray


def rapids():
    bed = Group("Bed")
    bed.box("Slate", (0, 1, -0.526), (24, 27, 0.28))
    bed.box("Spring", (0, 0, -0.224), (21, 20, 0.443))
    bed.box("Rock", (-3.444, 3.123, 0.207), (5.017, 3.713, 0.845))
    bed.box("Spring", (-3.455, 3.127, 0.641), (4.791, 3.795, 0.131))
    # Individually closed, irregular ribbons describe the lip of the weir.
    # After the lip the horizontal speed is constant and vertical acceleration is g.
    foam = foam_group()
    ribbons = Group("Weir")
    for i in range(24):
        x = -3.622 + i * 0.11
        width = rand(0.046, 0.068)
        speed = rand(0.769, 1.168)
        rings = []
        phase = rand(0, tau)
        for j in range(11):
            t = (j - 1) * 0.041
            q = width * (1.0 - 0.39 * t + sin(phase + j * 1.193) * 0.09)
            mid = x + 0.046 * sin(phase + 2.67 * t) * t
            y = 1.267 - t * speed
            z = 0.707 - 0.5 * G * max(t, 0) ** 2
            rings.append(
                [
                    (mid - q, y, z),
                    (mid + q, y, z - 0.004),
                    (mid + q, y + 0.038, z - 0.044),
                    (mid - q, y + 0.038, z - 0.044),
                ]
            )
        ribbons.add("Falls", dict(loft=dict(rings=rings, caps="strip")))
        foam.place((x, 1.236 - speed * 0.38, 0.026), rand(-12, 12), rand(0.63, 1.48))
    beads = Group("Drops", True)
    beads.rock("Falls", (0, 0, 0), (0.009, 0.009, 0.017), level=1)
    for i in range(157):
        x = rand(-3.64, -1.06)
        t = rand(0.03, 0.38)
        if i % 2:
            beads.place((x, 1.22 - 1.11 * t, 0.705 - 0.5 * G * t * t), 0, rand(0.46, 1.2))
        else:
            beads.place((x, rand(0.587, 0.96), 0.137 * rand(0.16, 1.0) ** 2), 0, rand(0.48, 1.4))
    for i in range(14):
        foam.place((rand(-0.031, 2.167), rand(0.48, 1.667), 0.012), rand(0, 180), rand(0.48, 1.11))


def forest():
    bank = Group("Boulders", True)
    for i in range(7):
        a, b = rand(-0.47, 0.47), rand(-0.451, 0.451)
        c = rand(0.14, 0.41)
        bank.rock(
            "Rock",
            (a, b, 0),
            (rand(0.276, 0.535), rand(0.291, 0.458), c),
            (rand(-18, 18), rand(-17, 17), rand(0, 360)),
            2,
        )
        if i % 2 == 0:
            bank.rock(
                "Moss",
                (a, b, c * 0.841),
                (0.214, 0.163, c * 0.21),
                (rand(-15, 15), rand(-13, 13), rand(0, 360)),
                1,
            )
    for x, y, z, s in [
        (-3.875, 0.863, 0.195, 1.51),
        (-1.01, 1.31, 0.184, 1.06),
        (-0.462, 1.948, 0.164, 1.486),
        (-3.227, -0.76, -0.063, 1.32),
        (-2.47, -2.631, -0.018, 1.09),
        (1.123, 0.182, -0.132, 0.73),
        (3.017, -0.25, -0.035, 1.091),
        (3.174, -2.921, 0.02, 1.222),
        (4.23, -1.74, -0.037, 1.551),
        (-3.824, -1.944, 0.367, 1.83),
        (0.3, -4.24, -0.13, 1.04),
        (-1.411, -0.538, -0.14, 0.49),
    ]:
        bank.place((x, y, z), rand(0, 360), s)
    for i in range(17):
        bank.place((rand(-8, 6), rand(5, 11), 0.269), rand(0, 360), rand(1.33, 2.68))
    pebble = Group("Pebble", True)
    pebble.rock("Rock", (0, 0, 0), (0.112, 0.127, 0.106), (14, 7, 0))
    for _ in range(192):
        pebble.place(
            (rand(-4.3, 4.0), rand(-5.3, 1.85), rand(-0.424, -0.257)),
            rand(0, 360),
            rand(0.482, 1.984),
        )
    trunk = Group("Alder", True)
    trunk.tube(
        "Bark",
        [
            (0, 0, 0, 0.653),
            (-0.12, 0, 1, 0.388),
            (0.157, 0.044, 3.713, 0.286),
            (0.243, -0.22, 5.341, 0.194),
            (-0.243, 0.17, 9.538, 0.088),
        ],
        5,
        0.218,
        18,
    )
    for i in range(7):
        c, s = cos(i * tau / 7), sin(i * tau / 7)
        x, y = rand(1.17, 2.134) * c, rand(1.1, 1.81) * s
        trunk.tube(
            "Bark",
            [
                (0, 0, 1.411, 0.147),
                (c * 0.37, s * 0.367, 0.645, 0.214),
                (x * 0.621, y * 0.621, 0.362, 0.151),
                (x, y, 0.179, 0.063),
                (x + c * 0.44, y + s * 0.27, -0.11, 0.022),
            ],
            5,
            0.174,
        )
    for n in range(6):
        a = n * tau / 6
        dx, dy = cos(a), sin(a)
        h = rand(3.47, 6.771)
        CROWNS.append(((1.82 * dx, 1.82 * dy, h + 1.013), degrees(a)))
        CROWNS.append(((2.2 * dx, 2.284 * dy, h + 1.701), degrees(a)))
        trunk.tube(
            "Bark",
            [
                (0, 0, h, 0.17),
                (dx, dy, h + 0.92, 0.081),
                (1.82 * dx, 1.82 * dy, h + 1.013, 0.044),
                (2.2 * dx, 2.284 * dy, h + 1.701, 0.017),
            ],
        )
    for i in range(8):
        trunk.rock(
            "Moss",
            (0.34 * cos(i), 0.34 * sin(i), rand(0.513, 1.002)),
            (0.172, 0.213, 0.131),
            (24, 15, 37 * i),
        )
    trunk.place((-4.196, 0.25, -0.036), -36, 1.164)
    for i in range(43):
        trunk.place((rand(-13, 8), rand(5.3, 21.0), -0.38), rand(0, 360), rand(0.56, 1.91))
    # A root curves down from the left bank to the water surface.
    wood = Group("Shore")
    for i in range(4):
        h = i * 0.113
        wood.tube(
            "Bark",
            [
                (-4.384 + h, 0.433, 1.471, 0.216),
                (-3.721, -0.91 + h, 0.479, 0.178),
                (-3.074 + h, -1.53, 0.219 + h, 0.153),
                (-2.688 + h, -1.72, 0.217, 0.075),
                (-1.623 + h, -2.41 + h, -0.235, 0.018),
            ],
            5,
            0.236,
            18,
        )
    wood.tube(
        "Bark",
        [
            (-4.183, 0.462, 2.141, 0.278),
            (-3.647, 0.7, 3.183, 0.184),
            (-2.736, 0.837, 3.24, 0.127),
            (-2.047, 1.27, 3.849, 0.064),
            (-1.164, 1.796, 3.766, 0.022),
        ],
    )


def leaf(g, mat, pos, size, angles):
    profile = [(0, 0.04), (0.19, 0.168), (0.52, 0.218), (0.831, 0.145), (1, 0.013)]
    rings = [
        [
            (u, 0, 0.046 * u * u + 0.018),
            (u, w, 0.046 * u * u),
            (u, 0, 0.046 * u * u - 0.015),
            (u, -w, 0.046 * u * u),
        ]
        for u, w in profile
    ]
    g.add(mat, dict(loft=dict(rings=rings, caps="fan")), pos, angles, (size,) * 3)


def plants():
    branch = Group("Autumn", True)
    branch.tube(
        "Bark",
        [(0, 0, 0, 0.012), (0.38, 0.063, 0.151, 0.009), (0.737, -0.054, 0.182, 0.003)],
        2,
        0.02,
        6,
    )
    for i in range(13):
        d = i / 12
        pos = (0.737 * d, 0.068 * sin(4 * d), 0.182 * d**0.67)
        leaf(
            branch,
            rng.choice(("Maple", "Amber", "Amber")),
            pos,
            rand(0.138, 0.31),
            (rand(-57, 32), rand(-34, 28), (-1) ** i * rand(33, 115)),
        )
    for i in range(23):
        branch.place(
            (-3.83 + i * 0.078, rand(0.35, 0.967), rand(3.112, 3.588)),
            rand(-117, 31),
            rand(0.62, 1.412),
        )
    for alder in [p for p in world["place"] if p["id"] == "Alder"]:
        x, y, z = alder["at"]
        scale = alder["scale"]
        yaw = alder["yaw"]
        c, s = cos(radians(yaw)), sin(radians(yaw))
        for (u, v, h), angle in CROWNS:
            pos = x + scale * (u * c - v * s), y + scale * (u * s + v * c), z + scale * h
            branch.place(pos, yaw + angle + rand(-56, 56), scale * rand(0.916, 1.71))
    under = Group("Understory")
    for i in range(81):
        x, y, z = rand(-8, -1.32), rand(3.33, 10.25), rand(0.51, 2.25)
        if i % 4 == 0:
            z *= 1.65
        a, b = rand(-0.216, 0.284), rand(-0.374, 0.381)
        under.tube(
            "Bark",
            [(x - a, y - b, -0.19, 0.052), (x - 0.056, y, z * 0.66, 0.019), (x, y, z, 0.009)],
            3,
            0.04,
            7,
        )
        for sign in (-1, 1):
            branch.place((x, y, z), 90 * sign + rand(-73, 72), rand(0.66, 1.226))
    frond = Group("Frond", True)
    frond.tube(
        "Fern", [(0, 0, 0, 0.009), (0.174, 0, 0.213, 0.007), (0.423, 0, 0.269, 0.002)], 3, 0, 6
    )
    for i in range(1, 11):
        u = i / 10
        x = 0.423 * u
        for sign in (-1, 1):
            leaf(
                frond,
                "Fern" if i % 4 != 3 else "Amber",
                (x, 0, 0.269 * (1 - (1 - u) ** 2)),
                0.13 * (1 - 0.66 * u),
                (16, -28 + 23 * u, sign * (67 - u * 36)),
            )
    for x, y, z in [
        (-2.87, -1.57, 0.412),
        (-1.112, 1.13, 0.492),
        (-2.186, -2.678, 0.227),
        (2.833, -0.361, 0.214),
        (-3.847, 0.81, 0.657),
        (3.36, -2.923, 0.388),
        (0.392, -4.273, 0.156),
        (-3.636, 1.567, 0.81),
    ]:
        for i in range(13):
            frond.place(
                (x + rand(-0.142, 0.142), y + rand(-0.124, 0.124), z - 0.086),
                rand(0, 360),
                rand(0.56, 1.8),
            )
    flake = Group("Leaf", True)
    leaf(flake, "Amber", (0, 0, 0), 0.122, (11, 1, 0))
    for _ in range(86):
        flake.place(
            (rand(-3.95, 3.93), rand(-4.84, 1.476), rand(0.002, 0.012)),
            rand(0, 360),
            rand(0.61, 1.19),
        )
    dust = Group("Pollen", True)
    dust.rock("Spore", (0, 0, 0), (0.004,) * 3, level=0)
    for _ in range(203):
        dust.place(
            (rand(-3.312, 0.46), rand(-0.113, 2.369), rand(0.309, 3.817)), 0, rand(0.37, 1.19)
        )


def shore():
    # Secondary concentric wakes at the falls and by the paddles.
    rim = Group("Ripples")
    for x, y, rx, ry in [
        (-2.093, 0.762, 1.14, 0.28),
        (0.51, 0.893, 0.7, 0.54),
        (-1.472, -1.082, 0.193, 0.103),
    ]:
        for i in range(7):
            a = rand(0.184, 2.1)
            r = rand(0.86, 2.12)
            pts = []
            for j in range(8):
                t = a + j * 0.143
                pts.append(
                    (
                        x + cos(t) * rx * r,
                        y - sin(t) * ry * r,
                        rand(-0.009, 0.003),
                        0.0019 + 0.00394 * sin(j * 0.448),
                    )
                )
            rim.tube("Falls", pts, 2, 0.014, 7)
    for i in range(68):
        u = rand(-0.82, 0.81)
        h = rand(0.017, 0.168) * (1 - u * u)
        rim.rock(
            "Spray",
            (0.34 + u * 0.36, rand(0.587, 1.622), h),
            (0.008, 0.008, rand(0.009, 0.027)),
            (0, rand(-54, -8), 0),
            0,
        )
    # Fringes on the wet stones and along the roof.
    for i in range(73):
        x = rand(-0.83, 5.251)
        rim.rock(
            "Moss",
            (x, 1.793, rand(3.029, 3.147)),
            (0.104, 0.09, rand(0.039, 0.072)),
            (rand(-21, 34), rand(-22, 26), 0),
            0,
        )
    # A distant succession of trunks behind the left bank.
    for j in range(9):
        x, y = -5.34 - j * 0.638, rand(1.7, 5.64)
        rim.tube(
            "Bark",
            [
                (x, y, -0.211, 0.582),
                (x - 0.141, y, 1.83, 0.419),
                (x - 0.72, y + 0.98, 4.23, 0.281),
                (x + 0.28, y + 1.416, 7.764, 0.163),
            ],
            5,
            0.207,
            16,
        )
    # A fluted fork against the sky, with bracket fungi.
    for i in range(4):
        x = -6.732 + 0.51 * i
        rim.tube(
            "Bark",
            [
                (x, 0.67, -0.37, 0.46),
                (x - 0.41, 0.81, 2.43, 0.31),
                (x - 0.72, 1.56, 4.52, 0.23),
                (x + 1.904, 1.937, 6.244, 0.065),
            ],
            4,
            0.27,
            14,
        )
    for i in range(9):
        h = 0.972 + i * 0.097
        x = -3.958 + 0.148 * sin(i * 0.46)
        rim.rock("Cedar", (x, 0.412, h), (0.174, 0.132, 0.034), (0, -11, 0), 2)
        rim.rock("Amber", (x, 0.412, h - 0.021), (0.161, 0.112, 0.012), (0, -11, 0), 1)


def light():
    return dict(
        size=[640, 360],
        samples=8,
        seed=121,
        sampling="stratified",
        bounces=3,
        indirect=dict(paths=2),
        denoise=True,
        time=0.25,
        background="85a7b3",
        environment=1.038,
        contrast=1.242,
        exposure=-0.122,
        camera=dict(
            target=[-0.126, 0.87, 1.201], fov=28.236, lens=dict(radius=0.0153, focus=9.325)
        ),
        sky=dict(zenith="a2cdff", horizon="ffedd7", ground="6c4938"),
        film=dict(toe=0.017, shoulder=0.37, saturation=1.192, bleach=0.482),
        direct_limit=8.39,
        indirect_limit=2.86,
        bloom=dict(threshold=1.06, strength=0.165, radius=0.043),
        atmosphere=dict(
            density=0.0316,
            start=6.123,
            distance=47,
            color="938871",
            anisotropy=0.53,
            steps=12,
            mist=dict(
                height=0.81,
                falloff=0.206,
                halo=0.31,
                strength=0.58,
                scale=0.831,
                drift=[0.15, -0.06, 0.023],
                seed=234,
            ),
        ),
        lights=[
            dict(power=5.31, color="ffd594", angle=6.125, **{"from": [-0.71, 0.33, 1.134]}),
            dict(power=0.913, color="ffead2", angle=25, **{"from": [0.24, -0.542, 0.618]}),
            dict(
                at=[1.87, -1.51, 4.511],
                power=168,
                color="ffd897",
                area=dict(target=[1.6, 1.1, 0.66], size=[3.321, 1.851]),
            ),
            dict(at=[3.111, 1.237, 2.297], power=8.77, color="ffb131", radius=0.091, range=3.967),
            dict(
                at=[-5.71, 8.146, 3.774],
                power=137,
                color="85baff",
                volume=0.891,
                radius=1.4,
                range=9.321,
            ),
            dict(
                at=[-2.382, 0.494, 5.136],
                power=1392,
                color="ffe8bc",
                volume=2.698,
                radius=0.124,
                range=9.45,
                spot=dict(
                    target=[-0.573, -0.259, 0.09],
                    inner=5.28,
                    outer=21.794,
                    seed=335,
                    breakup=0.93,
                    gobo=dict(scale=[2.409, 0.34], rotate=74, cutoff=0.086, softness=0.544),
                ),
            ),
        ],
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    folder = parser.parse_args().out
    folder.mkdir(parents=True, exist_ok=False)
    wheel()
    cottage()
    rapids()
    forest()
    plants()
    details()
    shore()
    with (folder / "brook.json").open("w", encoding="utf-8", newline="\n") as f:
        # Keep transforms and their prototypes on individual lines.
        prefix = {k: v for k, v in world.items() if k not in ("prototypes", "place")}
        f.write(json.dumps(prefix)[:-1])
        for name in ("prototypes", "place"):
            f.write(',\n  "' + name + '": [\n    ')
            f.write(
                ",\n    ".join(json.dumps(fmt(item), separators=(",", ":")) for item in world[name])
            )
            f.write("\n  ]")
        f.write("\n}\n")
    with (folder / "brook-light.json").open("w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(light(), indent=2) + "\n")


if __name__ == "__main__":
    main()
