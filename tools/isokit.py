"""isokit: build modular isostudy scene manifests (`*.scene.json`) from short Python scripts.

    from isokit import Scene
    s = Scene("demo", "A tiny machine")
    base = s.module("base", "Bench", fixed=True); base.box([0, 0, 0], [8, 6, 0.4], color=7)
    cpu = s.module("cpu", "CPU", "Runs the instructions."); cpu.server(3, 3)
    mem = s.module("mem", "Memory", "Holds code and data."); mem.db(6, 2)
    s.link("bus", "cpu", "mem", [[3.6, 3, 0.9], [6, 3, 0.9], [6, 2.9, 0.9]])
    s.pin("c-cpu", "cpu", "CPU")
    s.step("Overview", "Two modules on a bench.", pins=["c-cpu"])
    s.step("Apart", "Each module lifts out and re-seats.", explode=True)
    s.write("topics/demo.scene.json")

World: +z up; +x and +y come toward the viewer. A row that reads left→right on screen runs
along (+1, -1); `Scene.across(n, gap, centre, depth)` gives such positions.

Components only ever *touch* each other (never interpenetrate), so every module separates
cleanly when exploded and the painter's order stays exact. Run `isostudy validate <subject>`
after writing: it audits the assembled and exploded states.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

CAMERA = {"azimuth": 45, "elevation": 30, "scale": 24}
PAWN = [[0.45, 0], [0.45, 0.12], [0.22, 0.25], [0.18, 0.75], [0.32, 0.85], [0.36, 1.0], [0.3, 1.15], [0.16, 1.26], [0.0, 1.3]]


def _r(v):
    return [round(float(x), 3) for x in v]


class Module:
    def __init__(self, scene: "Scene", mid: str):
        self.scene, self.id, self.parts = scene, mid, []
        self.lo = [math.inf] * 3
        self.hi = [-math.inf] * 3

    # ---- bookkeeping
    def _add(self, kind: str, pid: str | None, shape: dict, color: int, lo, hi):
        pid = pid or f"{self.id}-{kind}{len(self.parts) + 1}"
        part = {"id": pid, "module": self.id, "color": color, "shape": shape}
        self.scene.parts.append(part)
        self.scene.part_box[pid] = (list(lo), list(hi))
        self.parts.append(pid)
        for k in range(3):
            self.lo[k] = min(self.lo[k], lo[k])
            self.hi[k] = max(self.hi[k], hi[k])
        return pid

    @property
    def top(self):
        """Centre of the module's top face (a good pin anchor)."""
        return [(self.lo[0] + self.hi[0]) / 2, (self.lo[1] + self.hi[1]) / 2, self.hi[2]]

    # ---- primitives
    def box(self, mn, size, color=0, pid=None, lid=False, round=None):
        """A box. `lid=True` draws it as a slab (line style): the whole lid, with an inset lip."""
        mn, size = _r(mn), _r(size)
        pid = self._add("box", pid, {"kind": "box", "min": mn, "size": size}, color, mn, [mn[i] + size[i] for i in range(3)])
        self._extra(pid, lid, round)
        return pid

    def cyl(self, base, radius, height, color=0, segments=32, pid=None, lid=False):
        base = _r(base)
        lo = [base[0] - radius, base[1] - radius, base[2]]
        hi = [base[0] + radius, base[1] + radius, base[2] + height]
        pid = self._add("cyl", pid, {"kind": "cylinder", "base": base, "radius": radius, "height": height, "segments": segments}, color, lo, hi)
        self._extra(pid, lid, None)
        return pid

    def _extra(self, pid, lid, round):
        if lid or round is not None:
            part = next(p for p in self.scene.parts if p["id"] == pid)
            if lid:
                part["lid"] = True
            if round is not None:
                part["round"] = round

    def tube(self, path, radius, color=7, pid=None):
        """A round bar or cable along a polyline, inside this module (a shackle, a handle)."""
        path = [_r(p) for p in path]
        lo = [min(p[k] for p in path) - radius for k in range(3)]
        hi = [max(p[k] for p in path) + radius for k in range(3)]
        return self._add("tube", pid, {"kind": "tube", "path": path, "radius": radius}, color, lo, hi)

    def marks(self, segs, style="lo", pid=None):
        """Lines lying on a face (no volume): slats, rules, vents, grids, ticks; `dash` for guides
        and links. `segs` = [[p0, p1], …] world points."""
        segs = [[_r(a), _r(b)] for a, b in segs]
        pts = [p for s in segs for p in s]
        lo = [min(p[k] for p in pts) for k in range(3)]
        hi = [max(p[k] for p in pts) for k in range(3)]
        return self._add("marks", pid, {"kind": "marks", "segs": segs, "style": style}, 7, lo, hi)

    def dots(self, pts, r=0.12, tones=None, face="z", pid=None):
        """Flat dots lying on a face: a dot code, lamps, ports. `tones` per dot: 0 off, 1 mid, 2 bright."""
        pts = [_r(p) for p in pts]
        e = {"x": [0, r, r], "y": [r, 0, r], "z": [r, r, 0]}[face]
        lo = [min(p[k] for p in pts) - e[k] for k in range(3)]
        hi = [max(p[k] for p in pts) + e[k] for k in range(3)]
        shape = {"kind": "dots", "at": pts, "radius": r}
        if tones is not None:
            shape["tones"] = list(tones)
        if face != "z":
            shape["face"] = face
        return self._add("dots", pid, shape, 7, lo, hi)

    def outline(self, corners, style="lo"):
        """A closed outline (marks) through world points: a slot, a panel line, a bay."""
        n = len(corners)
        return self.marks([[corners[i], corners[(i + 1) % n]] for i in range(n)], style)

    def lathe(self, base, profile, color=0, segments=28, pid=None):
        base = _r(base)
        r = max(p[0] for p in profile)
        lo = [base[0] - r, base[1] - r, base[2] + min(p[1] for p in profile)]
        hi = [base[0] + r, base[1] + r, base[2] + max(p[1] for p in profile)]
        return self._add("lathe", pid, {"kind": "lathe", "base": base, "profile": profile, "segments": segments}, color, lo, hi)

    def arrow(self, frm, to, color=5, width=0.3, pid=None):
        frm, to = _r(frm), _r(to)
        lo = [min(frm[i], to[i]) - width for i in range(3)]
        hi = [max(frm[i], to[i]) + width for i in range(3)]
        return self._add("arrow", pid, {"kind": "arrow", "from": frm, "to": to, "width": width}, color, lo, hi)

    # ---- stock components (x, y = footprint centre; z = what it stands on)
    def slab(self, x, y, w, d, h=0.3, z=0.4, color=7, pid=None):
        return self.box([x - w / 2, y - d / 2, z], [w, d, h], color, pid)

    def server(self, x, y, z=0.4, w=1.6, d=1.6, h=2.2, color=0, leds=3):
        """A tower with status lights on its two visible faces."""
        self.box([x - w / 2, y - d / 2, z], [w, d, h], color)
        for i in range(leds):
            zz = z + h - 0.35 - i * 0.38
            self.box([x - w / 2 + 0.25, y + d / 2, zz], [w - 0.5, 0.06, 0.14], 1 if i else 2)
            self.box([x + w / 2, y - d / 2 + 0.25, zz], [0.06, d - 0.5, 0.14], 1 if i else 2)
        return self

    def monitor(self, x, y, z=0.4, w=2.0, h=1.3, color=7, screen=0):
        """A screen on a stand, facing the viewer's left."""
        self.cyl([x, y, z], 0.35, 0.08, color, 20)
        self.cyl([x, y, z + 0.08], 0.09, 0.5, color, 12)
        self.box([x - 0.12, y - w / 2, z + 0.58], [0.24, w, h], color)
        self.box([x + 0.12, y - w / 2 + 0.1, z + 0.68], [0.04, w - 0.2, h - 0.2], screen)
        return self

    def docs(self, x, y, z=0.4, w=1.2, d=1.5, n=3, color=3):
        """A stack of documents (plans, specs, reports)."""
        for i in range(n):
            self.box([x - w / 2 + i * 0.05, y - d / 2 - i * 0.05, z + i * 0.09], [w, d, 0.08], color if i == n - 1 else 7)
        return self

    def db(self, x, y, z=0.4, r=0.8, disks=3, color=1):
        for i in range(disks):
            self.cyl([x, y, z + i * 0.5], r, 0.42, color, 32)
            if i < disks - 1:
                self.cyl([x, y, z + i * 0.5 + 0.42], r * 0.9, 0.08, 7, 32)
        return self

    def person(self, x, y, z=0.4, color=4, scale=1.0):
        return self.lathe([x, y, z], [[r * scale, h * scale] for r, h in PAWN], color, 24)

    def lamp(self, x, y, z=0.4, color=2, r=0.45):
        self.cyl([x, y, z], r * 1.15, 0.25, 7, 28)
        return self.lathe([x, y, z + 0.25], [[r, 0], [r, 0.08], [r * 0.9, 0.3], [r * 0.65, 0.5], [r * 0.3, 0.62], [0, 0.65]], color, 28)

    def gauge(self, x, y, z=0.4, r=0.8, color=3, needle=0.6):
        """A dial on a short post; `needle` 0..1 sets the reading."""
        self.cyl([x, y, z], r, 0.3, 7, 36)
        self.cyl([x, y, z + 0.3], r * 0.86, 0.06, color, 36)
        a = math.radians(200 - 220 * needle)
        self.arrow([x, y, z + 0.37], [x + r * 0.7 * math.cos(a), y - r * 0.7 * math.sin(a), z + 0.37], 5, 0.14)
        return self

    def tile(self, x, y, w=1.8, d=1.8, h=0.35, z=0.4, color=0):
        return self.box([x - w / 2, y - d / 2, z], [w, d, h], color)

    def pad(self, x, y, r=1.0, h=0.35, z=0.4, color=0):
        return self.cyl([x, y, z], r, h, color, 36)

    def bars(self, x, y, heights, z=0.4, w=0.4, color=1):
        """A small bar chart running left→right on screen."""
        for i, h in enumerate(heights):
            self.box([x + i * 0.55, y - i * 0.55, z], [w, w, h], color)
        return self

    def crate(self, x, y, z=0.4, w=2.4, d=2.4, h=1.8, color=7, lid=0):
        """A closed box (black box) with a lid band."""
        self.box([x - w / 2, y - d / 2, z], [w, d, h], color)
        self.box([x - w / 2 - 0.08, y - d / 2 - 0.08, z + h], [w + 0.16, d + 0.16, 0.18], lid)
        return self

    def lock(self, x, y, z=0.4, color=3):
        self.box([x - 0.5, y - 0.35, z], [1.0, 0.7, 0.8], color)
        self.box([x - 0.32, y - 0.1, z + 0.8], [0.12, 0.2, 0.5], 7)
        self.box([x + 0.2, y - 0.1, z + 0.8], [0.12, 0.2, 0.5], 7)
        self.box([x - 0.32, y - 0.1, z + 1.3], [0.64, 0.2, 0.12], 7)
        return self


    # ---- anatomy: recognisable objects built from real parts (both styles; made for `line`)
    def rack(self, x, y, z=0.4, w=1.6, d=1.4, units=3, uh=0.42, color=0):
        """A server rack: plinth, stacked units, a drive-bay strip and handles on each unit."""
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.12], 7)
        for i in range(units):
            zu = z + 0.12 + i * uh
            self.box([x - w / 2, y - d / 2, zu], [w, d, uh], color)
            self.box([x + w / 2, y - d / 2 + 0.2, zu + uh * 0.32], [0.06, d - 0.4, uh * 0.36], 7)
            self.box([x - w / 2 + 0.12, y + d / 2, zu + uh * 0.3], [0.14, 0.06, uh * 0.4], 7)
            self.box([x + w / 2 - 0.26, y + d / 2, zu + uh * 0.3], [0.14, 0.06, uh * 0.4], 7)
        return self

    def tray(self, x, y, w, d, z=0.4, h=0.3, t=0.12, color=7):
        """An open tray: a floor and four walls standing on it. Returns the floor's top z."""
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.1], color)
        zf = z + 0.1
        self.box([x - w / 2, y - d / 2, zf], [w, t, h], color)
        self.box([x - w / 2, y + d / 2 - t, zf], [w, t, h], color)
        self.box([x - w / 2, y - d / 2 + t, zf], [t, d - 2 * t, h], color)
        self.box([x + w / 2 - t, y - d / 2 + t, zf], [t, d - 2 * t, h], color)
        return zf

    def beads(self, x, y, z, n, r=0.12, h=0.18, cols=3, gap=0.32, color=5):
        """`n` small round tokens in a grid centred on (x, y)."""
        rows = (n + cols - 1) // cols
        for i in range(n):
            cx = x + (i % cols - (min(n, cols) - 1) / 2) * gap
            cy = y + (i // cols - (rows - 1) / 2) * gap
            self.cyl([cx, cy, z], r, h, color, 14)
        return self

    def tank(self, x, y, z=0.4, r=0.8, h=1.6, color=1):
        """A storage tank: two shell courses, a band between them, a domed roof."""
        self.cyl([x, y, z], r, h * 0.47, color, 40)
        self.cyl([x, y, z + h * 0.47], r * 1.05, 0.08, 7, 40)
        self.cyl([x, y, z + h * 0.47 + 0.08], r, h * 0.45, color, 40)
        top = z + h * 0.92 + 0.08
        self.lathe([x, y, top], [[r, 0], [r * 0.82, h * 0.1], [r * 0.45, h * 0.16], [0, h * 0.18]], 7, 32)
        return self

    def column(self, x, y, z=0.4, r=0.5, h=2.6, trays=4, color=0):
        """A distillation column: shell sections with tray collars, and a cap."""
        s = (h - 0.3) / trays
        for i in range(trays):
            zz = z + i * s
            self.cyl([x, y, zz], r, s - 0.08, color, 32)
            self.cyl([x, y, zz + s - 0.08], r * 1.14, 0.08, 7, 32)
        self.lathe([x, y, z + trays * s], [[r, 0], [r * 0.7, 0.18], [r * 0.25, 0.28], [0, 0.3]], 7, 28)
        return self

    def hopper(self, x, y, z=0.4, r=1.0, h=1.4, color=3):
        """A hopper: a pedestal and a funnel opening upward."""
        self.cyl([x, y, z], r * 0.28, 0.35, 7, 24)
        self.lathe([x, y, z + 0.35], [[r * 0.28, 0], [r * 0.95, h * 0.75], [r, h * 0.8], [r, h]], color, 36)
        return self

    def valve(self, x, y, z=0.4, r=0.32, color=2):
        """An inline valve: body, stem and a handwheel."""
        self.cyl([x, y, z], r, r * 1.1, 7, 24)
        self.cyl([x, y, z + r * 1.1], r * 0.16, r * 0.7, 7, 12)
        self.cyl([x, y, z + r * 1.8], r * 0.95, 0.07, color, 28)
        return self

    def press(self, x, y, z=0.4, w=1.4, h=2.0, color=4):
        """A stamping press: base, die, a column at the back, an arm and a ram over the die."""
        d = w * 0.9
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.3], 7)
        self.box([x - w * 0.3, y - d * 0.1, z + 0.3], [w * 0.6, d * 0.55, 0.12], 7)
        self.box([x - w * 0.4, y - d / 2, z + 0.3], [w * 0.8, 0.26, h - 0.3], color)
        self.box([x - w * 0.3, y - d / 2 + 0.26, z + h - 0.36], [w * 0.6, d * 0.62, 0.36], color)
        ram_top = z + h - 0.36
        ram_bot = z + 0.42 + 0.32
        self.cyl([x, y + d * 0.17, ram_bot], w * 0.16, ram_top - ram_bot, 7, 20)
        return self

    def house(self, x, y, z=0.4, w=1.0, color=3):
        """A house: walls, a door, and a stepped roof with a chimney."""
        self.box([x - w / 2, y - w / 2, z], [w, w, w * 0.7], color)
        self.box([x + w / 2, y - w * 0.15, z], [0.05, w * 0.3, w * 0.45], 7)
        zz = z + w * 0.7
        for k, f in enumerate([1.12, 0.8, 0.46]):
            self.box([x - w * f / 2, y - w * f / 2, zz], [w * f, w * f, w * 0.14], 7)
            zz += w * 0.14
        return self.box([x - w * 0.36, y - w * 0.36, zz], [w * 0.14, w * 0.14, w * 0.18], 7)

    def tower(self, x, y, z=0.4, r=0.6, h=2.6, color=0):
        """A control tower: a tapering shaft, a gallery, a glazed cab and a cap."""
        self.lathe([x, y, z], [[r, 0], [r * 0.62, h]], color, 32)
        self.cyl([x, y, z + h], r * 0.95, 0.08, 7, 32)
        self.cyl([x, y, z + h + 0.08], r * 0.6, 0.42, 1, 32)
        return self.lathe([x, y, z + h + 0.5], [[r * 0.72, 0], [r * 0.2, 0.22], [0, 0.26]], 7, 28)

    def container(self, x, y, z=0.4, w=1.8, d=0.9, h=0.8, ribs=4, color=3):
        """A shipping container: a box with corrugation ribs on its two visible faces."""
        self.box([x - w / 2, y - d / 2, z], [w, d, h], color)
        for i in range(ribs):
            u = x - w / 2 + (i + 0.5) * w / ribs - 0.04
            self.box([u, y + d / 2, z + 0.08], [0.08, 0.05, h - 0.16], 7)
        self.box([x + w / 2, y - d / 2 + 0.12, z + 0.08], [0.05, d - 0.24, h - 0.16], 7)
        return self

    def pier(self, x, y, z=0.4, w=5.0, d=1.6, bollards=3, color=7):
        """A pier: a deck and bollards along its front edge."""
        n = max(1, round(w / 1.4))
        for i in range(n):
            self.box([x - w / 2 + i * w / n, y - d / 2, z], [w / n, d, 0.18], color)
        for i in range(bollards):
            self.cyl([x - w / 2 + (i + 0.5) * w / bollards, y + d / 2 - 0.15, z + 0.18], 0.09, 0.2, 7, 12)
        return z + 0.18

    def belt(self, x0, y, length, z=0.4, w=1.2, slats=8, color=7):
        """A conveyor: legs, a bed and slats across it. Returns the slats' top z."""
        step = length / slats
        for lx in (x0 + 0.2, x0 + length - 0.4):
            self.box([lx, y - w / 2 + 0.1, z], [0.2, w - 0.2, 0.3], 7)
        # The bed in short sections, one per slat: long thin solids confuse the painter's order.
        for i in range(slats):
            self.box([x0 + i * step, y - w / 2, z + 0.3], [step, w, 0.14], color)
            self.box([x0 + i * step + step * 0.15, y - w / 2 + 0.06, z + 0.44], [step * 0.7, w - 0.12, 0.06], 7)
        return z + 0.5

    def stool(self, x, y, z=0.4, r=0.45, h=0.8, color=3):
        """A three-legged stool (legs inside the seat's footprint, under it)."""
        for k in range(3):
            a = math.radians(90 + 120 * k)
            self.cyl([x + r * 0.6 * math.cos(a), y + r * 0.6 * math.sin(a), z], 0.07, h, 7, 10)
        self.cyl([x, y, z + h], r, 0.1, color, 28)
        return z + h + 0.1

    def balance(self, x, y, z=0.4, w=2.0, color=2):
        """A beam balance: base, post, beam, and a pan on each end."""
        self.box([x - 0.4, y - 0.3, z], [0.8, 0.6, 0.15], 7)
        self.cyl([x, y, z + 0.15], 0.08, 0.9, 7, 12)
        self.box([x - w / 2, y - 0.08, z + 1.05], [w, 0.16, 0.08], color)
        for s in (-1, 1):
            self.cyl([x + s * (w / 2 - 0.3), y, z + 1.13], 0.32, 0.06, 7, 24)
        return self

    def card_box(self, x, y, z=0.4, w=1.2, d=0.9, n=5, color=3):
        """A card-index box: a tray with cards standing in it."""
        zf = self.tray(x, y, w, d, z, h=0.25, t=0.08, color=7)
        for i in range(n):
            cx = x - w / 2 + 0.16 + i * (w - 0.32) / max(1, n - 1)
            self.box([cx - 0.02, y - d / 2 + 0.14, zf], [0.04, d - 0.28, 0.42 + 0.04 * (i % 2)], color if i == n - 1 else 7)
        return self

    def clipboard(self, x, y, z=0.4, w=1.1, d=1.4, color=3):
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.06], 7)
        self.box([x - w / 2 + 0.08, y - d / 2 + 0.08, z + 0.06], [w - 0.16, d - 0.24, 0.04], color)
        return self.box([x - 0.2, y - d / 2 + 0.02, z + 0.1], [0.4, 0.16, 0.1], 7)

    def laptop(self, x, y, z=0.4, w=1.4, d=1.0, color=0):
        """A laptop: base with a keyboard deck, and the lid standing at its back edge."""
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.08], 7)
        self.box([x - w / 2 + 0.1, y - d / 2 + 0.3, z + 0.08], [w - 0.2, d * 0.45, 0.03], 7)
        return self.box([x - w / 2, y - d / 2, z + 0.08], [w, 0.06, d * 0.8], color)

    def phone(self, x, y, z=0.4, w=0.6, d=1.1, color=0):
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.1], 7)
        return self.box([x - w / 2 + 0.06, y - d / 2 + 0.1, z + 0.1], [w - 0.12, d - 0.2, 0.02], color)

    def cube_lattice(self, x, y, z=0.4, n=3, c=0.38, gap=0.05, color=4, hi=None):
        """An n×n×n stack of small cubes (an OLAP cube); `hi` = (i, j, k) of one marked cell."""
        s = c + gap
        o = (n * s - gap) / 2
        for k in range(n):
            for j in range(n):
                for i in range(n):
                    self.box([x - o + i * s, y - o + j * s, z + k * c], [c, c, c], color if (i, j, k) == hi else 7)
        return self

    def pegboard(self, x, y, z=0.4, cols=4, rows=3, pitch=0.6, color=0):
        w, d = cols * pitch, rows * pitch
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.12], 7)
        for r in range(rows):
            for c in range(cols):
                self.cyl([x - w / 2 + (c + 0.5) * pitch, y - d / 2 + (r + 0.5) * pitch, z + 0.12], 0.16, 0.3, color, 16)
        return self

    def stamp(self, x, y, z=0.4, color=5):
        """A rubber stamp: a die block and a turned handle."""
        self.box([x - 0.35, y - 0.25, z], [0.7, 0.5, 0.18], color)
        self.box([x - 0.3, y - 0.2, z + 0.18], [0.6, 0.4, 0.1], 7)
        return self.lathe([x, y, z + 0.28], [[0.12, 0], [0.09, 0.35], [0.2, 0.45], [0.18, 0.6], [0, 0.66]], 7, 20)

    def loupe(self, x, y, z=0.4, h=1.1, r=0.5, color=1):
        """An inspection magnifier on a stand: foot, post and a lens."""
        self.cyl([x, y, z], 0.38, 0.1, 7, 24)
        self.cyl([x, y, z + 0.1], 0.06, h, 7, 10)
        return self.cyl([x, y, z + 0.1 + h], r, 0.08, color, 36)

    def table(self, x, y, z=0.4, w=1.6, d=1.0, h=0.7, color=7):
        """A table: four legs under a top. Returns the top's z."""
        for sx in (-1, 1):
            for sy in (-1, 1):
                self.box([x + sx * (w / 2 - 0.16) - 0.06, y + sy * (d / 2 - 0.16) - 0.06, z], [0.12, 0.12, h], 7)
        self.box([x - w / 2, y - d / 2, z + h], [w, d, 0.08], color)
        return z + h + 0.08

    def toolbox(self, x, y, z=0.4, w=1.2, d=0.6, color=5):
        """A toolbox: body, lid and a carry handle."""
        self.box([x - w / 2, y - d / 2, z], [w, d, 0.5], color)
        self.box([x - w / 2 - 0.04, y - d / 2 - 0.04, z + 0.5], [w + 0.08, d + 0.08, 0.1], 7)
        for s in (-1, 1):
            self.box([x + s * 0.3 - 0.04, y - 0.04, z + 0.6], [0.08, 0.08, 0.25], 7)
        return self.box([x - 0.34, y - 0.04, z + 0.85], [0.68, 0.08, 0.08], 7)

    def scaffold(self, x, y, z=0.4, w=1.4, d=1.0, h=1.5, color=7):
        """A scaffold frame: four posts, a mid rail and a deck on top."""
        for sx in (-1, 1):
            for sy in (-1, 1):
                self.cyl([x + sx * (w / 2 - 0.08), y + sy * (d / 2 - 0.08), z], 0.06, h, 7, 10)
        self.box([x - w / 2 + 0.16, y + d / 2 - 0.14, z + h * 0.5], [w - 0.32, 0.06, 0.06], 7)
        return self.box([x - w / 2, y - d / 2, z + h], [w, d, 0.08], color)

    def terminal(self, x, y, z=0.4, color=0):
        """A workstation: a screen on a stand and a keyboard in front of it."""
        self.monitor(x, y, z, w=1.6, h=1.0, screen=color)
        return self.box([x + 0.5, y - 0.55, z], [0.45, 1.1, 0.07], 7)


class Scene:
    def __init__(self, sid: str, title: str, camera: dict | None = None, style: str = "solid"):
        self.id, self.title, self.camera = sid, title, camera or dict(CAMERA)
        self.parts, self.callouts, self.steps, self.mods = [], [], [], {}
        self.part_box = {}
        self.module_meta = []
        self.style = style
        self.answer_spec = None

    def answer(self, kind="lift", rest=0.12, mark=None, tour=(), reach=0.8):
        """How a line-style figure answers the pointer, how it rests, and where its tour goes."""
        a = {"kind": kind, "rest": rest, "reach": reach}
        if mark:
            a["mark"] = mark
        if tour:
            a["tour"] = list(tour)
        self.answer_spec = a
        return self

    def module(self, mid: str, title: str, info: str = "", fixed: bool = False, explode=None) -> Module:
        m = Module(self, mid)
        self.mods[mid] = m
        meta = {"id": mid, "title": title, "info": info}
        if fixed:
            meta["fixed"] = True
        if explode is not None:
            meta["explode"] = _r(explode)
        self.module_meta.append(meta)
        return m

    def link(self, pid: str, a: str, b: str, path, radius=0.12, color=7):
        """A cable/pipe from module `a` to module `b`; it stretches while they are apart."""
        self.parts.append({"id": pid, "link": [a, b], "color": color, "shape": {"kind": "tube", "path": [_r(p) for p in path], "radius": radius}})
        return pid

    def flow(self, pid: str, a: str, b: str, frm, to, color=5, width=0.3):
        """A flat arrow from module `a` to module `b` (level: from.z == to.z)."""
        self.parts.append({"id": pid, "link": [a, b], "color": color, "shape": {"kind": "arrow", "from": _r(frm), "to": _r(to), "width": width}})
        return pid

    def pin(self, cid: str, target, text: str, at=None, offset=None):
        """A callout on a module (anchored on its top unless `at` is given) or on a part id."""
        if target in self.mods:
            m = self.mods[target]
            anchor = at or m.top
            part = m.parts[0]
        elif target in self.part_box:
            lo, hi = self.part_box[target]
            anchor, part = at or [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, hi[2]], target
        else:
            if at is None:
                raise ValueError(f"pin {cid}: `{target}` is not a module or part; give `at`")
            anchor, part = at, target
        c = {"id": cid, "anchor": _r(anchor), "text": text, "part": part}
        if offset:
            c["offset"] = offset
        self.callouts.append(c)
        return cid

    def across(self, n: int, gap: float, centre=(6.0, 6.0), depth: float = 0.0):
        """`n` footprint centres in a row that reads left→right on screen, `gap` apart."""
        cx, cy = centre[0] + depth, centre[1] + depth
        h = gap / math.sqrt(2)
        return [(cx + (i - (n - 1) / 2) * h, cy - (i - (n - 1) / 2) * h) for i in range(n)]

    def _expand(self, ids):
        out = []
        for i in ids or []:
            if i in self.mods:
                out += self.mods[i].parts
                out += [p["id"] for p in self.parts if p.get("link") and i in p["link"]]
            else:
                out.append(i)
        return list(dict.fromkeys(out))

    def step(self, title, caption, pins=(), highlight=(), show=(), offsets=None, explode=False, pull=None):
        st = {"title": title, "caption": caption, "callouts": list(pins)}
        if highlight:
            st["highlight"] = self._expand(highlight)
        if show:
            st["show"] = self._expand(show)
        if offsets:
            st["offsets"] = [{"part": p, "by": _r(v)} for k, v in offsets.items() for p in self._expand([k])]
        if explode:
            st["explode"] = True
        if pull:
            st["pull"] = pull
        self.steps.append(st)

    def manifest(self) -> dict:
        m = {"schema": 1, "id": self.id, "title": self.title, "camera": self.camera}
        if self.style != "solid":
            m["style"] = self.style
        if self.answer_spec:
            m["answer"] = self.answer_spec
        m.update({"modules": self.module_meta, "parts": self.parts, "callouts": self.callouts, "steps": self.steps})
        return m

    def write(self, path):
        m = self.manifest()
        lines = ["{"]
        keys = list(m)
        for k in keys:
            v = m[k]
            comma = "," if k != keys[-1] else ""
            if isinstance(v, list) and v and isinstance(v[0], dict):
                lines.append(f'  "{k}": [')
                lines.append(",\n".join("    " + json.dumps(x, ensure_ascii=False) for x in v))
                lines.append("  ]" + comma)
            else:
                lines.append(f'  "{k}": {json.dumps(v, ensure_ascii=False)}{comma}')
        lines.append("}")
        Path(path).write_text("\n".join(lines) + "\n")
