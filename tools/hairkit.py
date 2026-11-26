"""hairkit: isokit objects in the forms of the Hairline figures.

The shapes follow the figures of `@lucasmarkes/hairline` (MIT License, Copyright (c) 2026 Lucas
Marques): the server cabinet of blades, crates with a dot code on the lid, a belt with slats
and a gate, a stack of frames, a hub with tiles and dashed links, a field of pillars, an
exploded stack of layers, a terminal window, a patch panel, a router, a loupe over a ruled
sheet, a garment rail, a wire basket, a plug and socket, a padlock, a phone in layers, a thin
laptop, a commit rail, a dot matrix, a turntable, a tray of cards, a stack of sieves, a chest of
drawers, a bank of lockers and a keyboard. Each function draws into an isokit `Module` `m` at
world position (x, y) standing on z, in world units (one unit is about one grid cell), and
returns what a caller usually needs next (a top z, or the points it placed).

Rules kept from the package: rounded solids, lids drawn whole on slabs, dim marks for the
details a real object has (slats, vents, rules, bays), dashed lines only for guides and links,
dots for codes, lamps and ports, and nothing written on anything.
"""

from __future__ import annotations

import math


def frange(a, b, step):
    out, v = [], a
    while v <= b + 1e-9:
        out.append(v)
        v += step
    return out


# ---------------------------------------------------------------- bases and slabs
def plinth(m, x0, y0, x1, y1, z=0.4, h=0.3, color=7):
    """A rounded base slab with its lid drawn whole. Returns its top z."""
    m.box([x0, y0, z], [x1 - x0, y1 - y0, h], color, lid=True)
    return z + h


def tile(m, x, y, z, w=1.6, d=1.6, t=0.25, color=7):
    """A thin tile (a node, a package, a frame) with its lid drawn whole. Returns its top z."""
    m.box([x - w / 2, y - d / 2, z], [w, d, t], color, lid=True)
    return z + t


def floor_grid(m, x0, y0, x1, y1, z, pitch=1.0):
    """A faint grid on a floor."""
    segs = [[[x, y0, z], [x, y1, z]] for x in frange(x0, x1, pitch)]
    segs += [[[x0, y, z], [x1, y, z]] for y in frange(y0, y1, pitch)]
    m.marks(segs, "lo")


def dashlink(m, a, b, z, trim=0.0):
    """A dashed link on the floor from a to b (x, y), trimmed by `trim` at both ends."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    L = math.hypot(dx, dy) or 1
    ux, uy = dx / L, dy / L
    m.marks([[[a[0] + ux * trim, a[1] + uy * trim, z], [b[0] - ux * trim, b[1] - uy * trim, z]]], "dash")


# ---------------------------------------------------------------- crates, belt, gate
def crate(m, x, y, z, s=1.2, code=0b101010101, color=7):
    """A rounded crate with its serial as a 3 × 3 dot code on the lid (bit 0 top-left)."""
    m.box([x - s / 2, y - s / 2, z], [s, s, s], color, round=s * 0.18)
    p = s * 0.2
    pts = [[x + ((b % 3) - 1) * p, y + ((b // 3) - 1) * p, z + s] for b in range(9)]
    m.dots(pts, r=s * 0.05, tones=[1 if (code >> b) & 1 else 0 for b in range(9)])
    return z + s


def belt(m, x0, y, length, z=0.4, w=1.8, t=0.32, pitch=1.1, color=7):
    """A conveyor belt: one rounded slab with slats across it. Returns the belt's top z."""
    m.box([x0, y - w / 2, z], [length, w, t], color)
    m.marks([[[x, y - w / 2 + 0.3, z + t], [x, y + w / 2 - 0.3, z + t]] for x in frange(x0 + 0.5, x0 + length - 0.4, pitch)])
    return z + t


def gate(m, x, y0, y1, z=0.4, h=2.4, color=7):
    """A gate across a belt: two posts outside it and a lintel over it."""
    for yy in (y0 - 0.45, y1 + 0.15):
        m.box([x - 0.16, yy, z], [0.32, 0.3, h - 0.3], color)
    m.box([x - 0.16, y0 - 0.45, z + h - 0.3], [0.32, y1 - y0 + 0.9, 0.3], color)


# ---------------------------------------------------------------- stacks, hubs, trees
def stack(m, x, y, z, n=5, w=3.0, t=0.3, pitch=0.7, jitter=((-0.1, 0.06), (0.1, -0.08), (-0.03, -0.1), (0.12, 0.07), (0, 0)), color=7):
    """A stack of thin frames over a base plate, each a little off the one below (a call stack,
    a pile of layers). Returns the frames' z values."""
    plinth(m, x - w / 2 - 0.4, y - w / 2 - 0.4, x + w / 2 + 0.4, y + w / 2 + 0.4, z, 0.25)
    zs = []
    for k in range(n):
        jx, jy = jitter[k % len(jitter)]
        zz = z + 0.25 + 0.2 + k * pitch
        m.box([x - w / 2 + jx, y - w / 2 + jy, zz], [w, w, t], color, lid=True)
        zs.append(zz)
    return zs


def hub(m, x, y, z, s=2.0, h=0.6, color=0):
    """A thick hub plate with its lid drawn whole."""
    m.box([x - s / 2, y - s / 2, z], [s, s, h], color, lid=True)
    return z + h


# ---------------------------------------------------------------- cabinet, drawers, lockers
def cabinet(m, x, y, z=0.4, w=4.0, d=2.6, n=8, u=0.5, outs=None, lit=None, color=7):
    """A server cabinet of `n` 1U blades between two rails, on a plinth. Each blade: a faceplate
    with ears, four drive bays, a vent and a status lamp; `outs[i]` slides blade i out (world
    units), `lit` is the blade whose lamp is on. Returns the faceplates' front y."""
    outs = outs or [0] * n
    zp = plinth(m, x - w / 2 + 0.1, y - d / 2 + 0.1, x + w / 2 - 0.1, y + d / 2 - 0.1, z, 0.3)
    H = n * u + 0.4
    m.box([x - w / 2, y - d / 2, zp], [w, d, H], color)
    yf = y + d / 2
    ear, ft = 0.25, 0.12
    for i in range(n):
        zb = zp + 0.2 + i * u
        o = outs[i]
        if o > 0.02:
            m.box([x - w / 2 + 0.15, yf, zb + 0.03], [w - 0.3, o, u - 0.06], 7)
        y1 = yf + o
        m.box([x - w / 2 - ear, y1, zb], [w + 2 * ear, ft, u - 0.04], 7, round=0.06)
        f = y1 + ft
        bays = []
        for k in range(4):
            bx = x - w / 2 + 0.25 + k * 0.42
            bays += [[[bx, f, zb + 0.12], [bx + 0.34, f, zb + 0.12]], [[bx, f, zb + u - 0.16], [bx + 0.34, f, zb + u - 0.16]],
                     [[bx, f, zb + 0.12], [bx, f, zb + u - 0.16]], [[bx + 0.34, f, zb + 0.12], [bx + 0.34, f, zb + u - 0.16]]]
        bays += [[[vx, f, zb + 0.12], [vx, f, zb + u - 0.16]] for vx in frange(x + 0.2, x + 0.9, 0.12)]
        m.marks(bays, "lo")
        m.dots([[x + w / 2 - 0.35, f, zb + u / 2 - 0.02]], r=0.07, tones=[2 if i == lit else 0], face="y")
    return yf


def drawers(m, x, y, z=0.4, w=2.8, d=3.0, n=3, pitch=0.9, out=None, color=7):
    """A chest of `n` drawers on a plinth. `out` = (index, distance) slides one drawer out, showing
    its box and two dividers. Fronts have a lip and a pull."""
    zp = plinth(m, x - w / 2 + 0.15, y - d / 2 + 0.15, x + w / 2 - 0.15, y + d / 2 - 0.15, z, 0.25)
    H = n * pitch + 0.3
    m.box([x - w / 2, y - d / 2, zp], [w, d, H], color)
    yf = y + d / 2
    for k in range(n):
        z0 = zp + 0.15 + k * pitch
        o = out[1] if out and out[0] == k else 0.0
        if o > 0.02:
            # the drawer's box: floor and two side walls and two dividers, out on its runners
            m.box([x - w / 2 + 0.3, yf, z0 + 0.12], [w - 0.6, o, 0.06], 7)
            for wx in (x - w / 2 + 0.3, x + w / 2 - 0.36):
                m.box([wx, yf, z0 + 0.18], [0.06, o, pitch * 0.45], 7)
            for dv in (x - (w - 0.6) / 6, x + (w - 0.6) / 6):
                m.box([dv - 0.02, yf + 0.1, z0 + 0.18], [0.04, max(0.05, o - 0.2), pitch * 0.32], 7)
        m.box([x - w / 2 + 0.12, yf + o, z0], [w - 0.24, 0.12, pitch - 0.08], 7, lid=False)
        m.box([x - 0.3, yf + o + 0.12, z0 + pitch * 0.55], [0.6, 0.08, 0.1], 7)
    return yf


def lockers(m, x, y, z=0.4, cols=4, rows=2, w=1.2, hr=1.9, d=1.6, open_door=None, color=7):
    """A bank of lockers on a plinth. Doors carry three vent slots, a name plate and a handle;
    `open_door` = (col, row) stands that door open at a right angle, showing its empty locker."""
    BW, BH = cols * w + 0.3, rows * hr + 0.3
    zp = plinth(m, x - BW / 2 - 0.2, y - d / 2 - 0.2, x + BW / 2 + 0.2, y + d / 2 + 0.2, z, 0.3)
    m.box([x - BW / 2, y - d / 2, zp], [BW, d, BH], color)
    f = y + d / 2
    for c in range(cols):
        for r in range(rows):
            x0, z0 = x - BW / 2 + 0.15 + c * w + 0.05, zp + 0.15 + r * hr + 0.05
            dw, dh = w - 0.1, hr - 0.1
            if open_door == (c, r):
                m.outline([[x0, f, z0], [x0 + dw, f, z0], [x0 + dw, f, z0 + dh], [x0, f, z0 + dh]], "mid")
                m.box([x0 - 0.08, f, z0], [0.08, dw * 0.85, dh], 7)
                continue
            m.box([x0, f, z0], [dw, 0.08, dh], 7)
            ff = f + 0.08
            m.marks([[[x0 + 0.2, ff, z0 + dh - 0.3 - k * 0.16], [x0 + dw - 0.2, ff, z0 + dh - 0.3 - k * 0.16]] for k in range(3)])
            m.outline([[x0 + dw / 2 - 0.25, ff, z0 + dh - 1.0], [x0 + dw / 2 + 0.25, ff, z0 + dh - 1.0],
                       [x0 + dw / 2 + 0.25, ff, z0 + dh - 0.8], [x0 + dw / 2 - 0.25, ff, z0 + dh - 0.8]])
            m.box([x0 + dw - 0.22, ff, z0 + dh / 2 - 0.25], [0.1, 0.08, 0.5], 7)


def keyboard(m, x, y, z=0.4, cols=10, rows=4, u=0.6, home=None, color=7):
    """A keyboard: a case and rows of keys, each a small slab. `home` = (col, row) of a key
    drawn sunk (pressed). Returns the keys' rest top z."""
    W, D = cols * u + 0.3, rows * u + 0.3
    m.box([x - W / 2, y - D / 2, z], [W, D, 0.3], color, lid=True)
    for r in range(rows):
        for c in range(cols):
            h = 0.12 if (c, r) == home else 0.24
            m.box([x - W / 2 + 0.15 + c * u + 0.05, y - D / 2 + 0.15 + r * u + 0.05, z + 0.3], [u - 0.1, u - 0.1, h], 7, round=0.08)
    return z + 0.54


# ---------------------------------------------------------------- fields and layers
def terrain(m, x0, y0, z, heights, cell=0.7, foot=0.58, color=7, peak_mark=True):
    """A field of pillars on a plinth; `heights[j][i]` per pillar. A 3 × 3 dot mark rides the
    tallest lid. Returns the pillar footprints' centres."""
    nj, ni = len(heights), len(heights[0])
    plinth(m, x0 - 0.3, y0 - 0.3, x0 + ni * cell + 0.3, y0 + nj * cell + 0.3, z, 0.25)
    zb = z + 0.25
    best, centres = (0, 0, -1), []
    for j in range(nj):
        for i in range(ni):
            cx, cy = x0 + i * cell + cell / 2, y0 + j * cell + cell / 2
            h = max(0.05, heights[j][i])
            m.box([cx - foot / 2, cy - foot / 2, zb], [foot, foot, h], color, round=0.12)
            centres.append((cx, cy, zb + h))
            if h > best[2]:
                best = (cx, cy, h)
    if peak_mark:
        cx, cy, h = best
        p = foot * 0.22
        m.dots([[cx + a * p, cy + b * p, zb + h] for b in (-1, 0, 1) for a in (-1, 0, 1)], r=0.035, tones=[1] * 4 + [2] + [1] * 4)
    return centres


def layers(m, x, y, z, w=4.0, d=3.0, n=4, gap=0.9, t=0.18, content=None, color=7):
    """A stack of layers held apart (an exploded window, a protocol stack): plates with their
    lids whole, content marks on each top, and dashed guides dropping from each plate's corners
    to the one below. `content(k, top_z)` returns marks for layer k. Returns the tops' z."""
    tops = []
    for k in range(n):
        z0 = z + k * (t + gap)
        if k > 0:
            corners = [(x - w / 2 + 0.2, y + d / 2 - 0.2), (x + w / 2 - 0.2, y + d / 2 - 0.2), (x + w / 2 - 0.2, y - d / 2 + 0.2)]
            m.marks([[[cx, cy, z0 - gap], [cx, cy, z0]] for cx, cy in corners], "dash")
        m.box([x - w / 2, y - d / 2, z0], [w, d, t], color, lid=True)
        tops.append(z0 + t)
        if content:
            segs = content(k, z0 + t)
            if segs:
                m.marks(segs, "lo")
    return tops


def dot_matrix(m, x, y, z, rows, pitch=0.42, r=0.13, color=7):
    """A plate with a dot matrix on it; `rows` are strings of '#' (lit) and '.' (dim)."""
    nr, nc = len(rows), len(rows[0])
    W, D = nc * pitch + 0.5, nr * pitch + 0.5
    m.box([x - W / 2, y - D / 2, z], [W, D, 0.25], color, lid=True)
    pts, tones = [], []
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            pts.append([x - W / 2 + 0.25 + (i + 0.5) * pitch, y - D / 2 + 0.25 + (j + 0.5) * pitch, z + 0.25])
            tones.append(1 if ch == "#" else 0)
    m.dots(pts, r=r, tones=tones)


# ---------------------------------------------------------------- upright panels (facing +y)
def terminal_window(m, x, y, z, w=4.0, h=3.0, t=0.2, rows=None, color=7):
    """A terminal window standing upright, facing +y (toward the viewer's left): a title bar with
    three buttons, rows of output as rounded bars of different lengths, a prompt bar with a
    chevron and a cursor. `rows` = [(indent, length), …] in units of w."""
    rows = rows or [(0, 0.7), (0.1, 0.5), (0.1, 0.62), (0, 0.4), (0.2, 0.55), (0, 0.66)]
    m.box([x - w / 2, y - t, z], [w, t, h], color, round=0.15)
    f = y
    m.marks([[[x - w / 2 + 0.1, f, z + h - 0.4], [x + w / 2 - 0.1, f, z + h - 0.4]], [[x - w / 2 + 0.1, f, z + 0.45], [x + w / 2 - 0.1, f, z + 0.45]]], "lo")
    m.dots([[x - w / 2 + 0.3 + k * 0.25, f, z + h - 0.2] for k in range(3)], r=0.07, tones=[1, 1, 1], face="y")
    top, bottom = z + h - 0.6, z + 0.7
    step = (top - bottom) / max(1, len(rows))
    bar = min(0.14, step * 0.6)
    for k, (ind, L) in enumerate(rows):
        zz = top - (k + 0.6) * step
        m.box([x - w / 2 + 0.3 + ind * w, f, zz - bar / 2], [L * (w - 0.6), 0.06, bar], 7, round=0.05)
    m.marks([[[x - w / 2 + 0.3, f, z + 0.3], [x - w / 2 + 0.42, f, z + 0.22]], [[x - w / 2 + 0.42, f, z + 0.22], [x - w / 2 + 0.3, f, z + 0.14]]], "mid")
    m.box([x - w / 2 + 0.6, f, z + 0.13], [0.12, 0.06, 0.2], 7)


def patch_panel(m, x, y, z, ports=6, rows=2, pitch=0.45, plugged=None, color=7):
    """A rack patch panel: a shallow body, a face plate with ears, jacks in rows; `plugged`
    lists (col, row) jacks holding a plug with its boot. Returns the jacks' (x, z) centres."""
    W, H = ports * pitch + 1.0, rows * 0.5 + 0.4
    m.box([x - W / 2 + 0.3, y - 0.8, z], [W - 0.6, 0.8, H], color)
    m.box([x - W / 2, y, z], [W, 0.1, H], 7, round=0.06)
    f = y + 0.1
    for ex in (x - W / 2 + 0.15, x + W / 2 - 0.25):
        m.marks([[[ex, f, z + 0.2], [ex + 0.1, f, z + 0.2]], [[ex, f, z + H - 0.2], [ex + 0.1, f, z + H - 0.2]]], "mid")
    centres = []
    for r in range(rows):
        for c in range(ports):
            cx, cz = x - (ports - 1) * pitch / 2 + c * pitch, z + 0.45 + r * 0.5
            centres.append((cx, cz))
            if plugged and (c, r) in plugged:
                m.box([cx - 0.14, f, cz - 0.12], [0.28, 0.3, 0.24], 7, round=0.05)
            else:
                m.outline([[cx - 0.14, f, cz - 0.12], [cx + 0.14, f, cz - 0.12], [cx + 0.14, f, cz + 0.12], [cx - 0.14, f, cz + 0.12]], "mid")
    return centres


def socket_plate(m, x, y, z, w=1.4, h=1.4, t=0.12, color=7):
    """A wall plate with a socket, standing in the x–z plane facing +y."""
    m.box([x - w / 2, y - t, z], [w, t, h], color, round=0.12)
    m.dots([[x - 0.2, y, z + h / 2], [x + 0.2, y, z + h / 2]], r=0.09, tones=[0, 0], face="y")


def padlock(m, x, y, z, s=1.2, open_=0.0, color=7):
    """A padlock: a body with a keyway on its face and a U-shaped shackle as one round bar.
    `open_` lifts the shackle out (0 shut … 1 out)."""
    m.box([x - s / 2, y - s * 0.3, z], [s, s * 0.6, s * 0.8], color, round=0.15)
    f = y + s * 0.3
    m.marks([[[x, f, z + s * 0.25], [x, f, z + s * 0.45]]], "mid")
    m.dots([[x, f, z + s * 0.5]], r=0.06, tones=[0], face="y")
    lift = 0.35 * s * open_
    top = z + s * 0.8
    r = s * 0.3
    path = [[x - r, y, top], [x - r, y, top + 0.35 * s + lift]]
    for k in range(1, 8):
        a = math.pi - k * math.pi / 8
        path.append([x + r * math.cos(a), y, top + 0.35 * s + lift + r * math.sin(a)])
    path += [[x + r, y, top + 0.35 * s + lift], [x + r, y, top + lift]]
    m.tube(path, s * 0.06)
    return path


def router(m, x, y, z, w=2.4, d=1.4, antennas=4, lean=None, color=7):
    """A low router: status lights along its front edge, antennas on bosses along its back."""
    m.box([x - w / 2, y - d / 2, z], [w, d, 0.35], color, lid=True, round=0.2)
    m.dots([[x - w / 2 + 0.3 + k * 0.25, y + d / 2, z + 0.17] for k in range(6)], r=0.05, tones=[2, 1, 1, 1, 0, 0], face="y")
    for k in range(antennas):
        ax = x - w / 2 + 0.35 + k * (w - 0.7) / max(1, antennas - 1)
        m.cyl([ax, y - d / 2 + 0.25, z + 0.35], 0.12, 0.12, 7, 16)
        m.lathe([ax, y - d / 2 + 0.25, z + 0.47], [[0.07, 0], [0.05, 1.4], [0.03, 1.5], [0, 1.52]], 7, 12)


def ruled_sheet(m, x, y, z, w=3.0, d=4.0, pitch=0.35, margin=0.6, color=7):
    """A sheet of paper lying flat, ruled, with a margin line and nothing written on it."""
    m.box([x - w / 2, y - d / 2, z], [w, d, 0.04], color, lid=True)
    zt = z + 0.04
    rules = [[[x - w / 2 + 0.2, yy, zt], [x + w / 2 - 0.2, yy, zt]] for yy in frange(y - d / 2 + 0.6, y + d / 2 - 0.3, pitch)]
    rules.append([[x - w / 2 + margin, y - d / 2 + 0.2, zt], [x - w / 2 + margin, y + d / 2 - 0.2, zt]])
    m.marks(rules, "lo")
    return zt


def stand_loupe(m, x, y, z, r=0.7, h=1.0, color=1):
    """A stand loupe: three thin legs and a glass with a thin rim, standing over a sheet."""
    for k in range(3):
        a = math.radians(90 + 120 * k)
        m.cyl([x + r * 0.85 * math.cos(a), y + r * 0.85 * math.sin(a), z], 0.04, h, 7, 8)
    m.cyl([x, y, z + h], r, 0.08, color, 40, lid=True)


def rail(m, x0, y, z, length=5.0, h=3.0, hangers=6, rest=None, color=7):
    """A garment rail on two uprights with bare hangers. `rest[k]` offsets hanger k along the bar."""
    for xx in (x0, x0 + length):
        m.box([xx - 0.35, y - 0.35, z], [0.7, 0.7, 0.1], 7)
        m.cyl([xx, y, z + 0.1], 0.07, h, 7, 10)
    m.box([x0 - 0.1, y - 0.06, z + 0.1 + h], [length + 0.2, 0.12, 0.12], color)
    top = z + 0.1 + h
    for k in range(hangers):
        hx = x0 + 0.6 + k * (length - 1.2) / max(1, hangers - 1) + (rest[k] if rest else 0)
        m.cyl([hx, y, top - 0.22], 0.03, 0.22, 7, 8)
        m.box([hx - 0.5, y - 0.04, top - 0.34], [1.0, 0.08, 0.12], 7, round=0.04)


def basket(m, x, y, z, w=2.4, d=1.6, h=1.0, color=7):
    """A wire basket: a solid floor, a solid rim, dim wires between them, and a bail handle."""
    m.box([x - w / 2, y - d / 2, z], [w, d, 0.1], color, lid=True)
    zr = z + h
    t = 0.08
    m.box([x - w / 2, y - d / 2, zr], [w, t, t], 7)
    m.box([x - w / 2, y + d / 2 - t, zr], [w, t, t], 7)
    m.box([x - w / 2, y - d / 2 + t, zr], [t, d - 2 * t, t], 7)
    m.box([x + w / 2 - t, y - d / 2 + t, zr], [t, d - 2 * t, t], 7)
    # one marks part per face, so each stays a flat plane (no volume to collide with)
    m.marks([[[xx, y + d / 2, z + 0.1], [xx, y + d / 2, zr]] for xx in frange(x - w / 2 + 0.2, x + w / 2 - 0.2, 0.25)], "lo")
    m.marks([[[x + w / 2, yy, z + 0.1], [x + w / 2, yy, zr]] for yy in frange(y - d / 2 + 0.2, y + d / 2 - 0.2, 0.25)], "lo")


def commit_rail(m, x0, y, z, n=6, pitch=1.4, color=7):
    """A history rail: a strip with round pads and a puck seated on each. Returns pad centres."""
    m.box([x0 - 0.4, y - 0.18, z], [(n - 1) * pitch + 0.8, 0.36, 0.08], 7)
    pads = []
    for k in range(n):
        cx = x0 + k * pitch
        m.cyl([cx, y, z + 0.08], 0.42, 0.06, 7, 32)
        m.cyl([cx, y, z + 0.14], 0.3, 0.22, color, 28, lid=True)
        pads.append((cx, y))
    return pads


def turntable(m, x, y, z, r=2.2, color=7):
    """A turntable: a base and a platter with its lid drawn whole. Returns the platter top z."""
    m.cyl([x, y, z], r * 0.85, 0.25, 7, 48)
    m.cyl([x, y, z + 0.25], r, 0.2, color, 64, lid=True)
    return z + 0.45


def card_tray(m, x, y, z, n=8, w=3.4, d=3.2, up=None, color=7):
    """A tray of cards standing in a row along x; card `up` stands raised. Each card has a
    punched tab (a dot)."""
    m.box([x - w / 2, y - d / 2, z], [w, d, 0.12], 7, lid=True)
    zt = z + 0.12
    for k in range(n):
        cx = x - w / 2 + 0.3 + k * (w - 0.6) / max(1, n - 1)
        lift = 0.6 if k == up else 0.0
        m.box([cx - 0.03, y - d / 2 + 0.25, zt + lift], [0.06, d - 0.5, 1.4], color if k == up else 7)
        m.dots([[cx + 0.03, y + d / 2 - 0.5, zt + lift + 1.25]], r=0.06, tones=[2 if k == up else 0], face="x")


def sieves(m, x, y, z, r=1.4, n=3, h=0.45, gap=0.0, color=7):
    """A stack of test sieves over a pan; each drum has a mesh of chords across its mouth."""
    m.cyl([x, y, z], r, 0.3, 7, 64, lid=True)
    zz = z + 0.3
    for k in range(n):
        zz += gap
        m.cyl([x, y, zz], r, h, color, 64, lid=True)
        top = zz + h
        ri = r * 0.82
        segs = []
        for c in (-0.5, -0.25, 0, 0.25, 0.5):
            hw = math.sqrt(max(0.0, 1 - c * c)) * ri
            segs.append([[x + c * ri, y - hw, top], [x + c * ri, y + hw, top]])
            segs.append([[x - hw, y + c * ri, top], [x + hw, y + c * ri, top]])
        m.marks(segs, "lo")
        zz = top
    return zz


def phone_layers(m, x, y, z, w=2.0, d=3.8, gap=0.7):
    """A phone in four layers held apart, from the bottom: glass with its notch, an L-shaped board
    with chips, a battery with its tab, and the back shell with a camera bump."""
    t = 0.12
    zg = z
    m.box([x - w / 2, y - d / 2, zg], [w, d, t], 7, lid=True)
    m.marks([[[x - 0.3, y - d / 2 + 0.25, zg + t], [x + 0.3, y - d / 2 + 0.25, zg + t]]], "mid")
    zb = zg + t + gap
    m.box([x - w / 2 + 0.1, y - d / 2 + 0.1, zb], [w - 0.2, 1.1, t], 7, lid=True)
    m.box([x + w / 2 - 0.7, y - d / 2 + 1.2, zb], [0.6, d - 1.3, t], 7, lid=True)
    for (cx, cy) in [(x - 0.4, y - d / 2 + 0.55), (x + 0.2, y - d / 2 + 0.5), (x + w / 2 - 0.4, y)]:
        m.box([cx - 0.15, cy - 0.15, zb + t], [0.3, 0.3, 0.06], 7)
    zt = zb + t + gap
    m.box([x - w / 2 + 0.15, y - d / 2 + 1.3, zt], [w - 0.9, d - 1.6, 0.18], 3, lid=True)
    zs = zt + 0.18 + gap
    m.box([x - w / 2, y - d / 2, zs], [w, d, t], 7, lid=True)
    m.cyl([x - w / 2 + 0.45, y - d / 2 + 0.45, zs + t], 0.22, 0.08, 7, 24)
    m.cyl([x - w / 2 + 0.45, y - d / 2 + 0.95, zs + t], 0.22, 0.08, 7, 24)
    for k, z0 in enumerate([zb, zt, zs]):
        m.marks([[[x + w / 2 - 0.15, y + d / 2 - 0.15, z0 - gap], [x + w / 2 - 0.15, y + d / 2 - 0.15, z0]]], "dash")
    return [zg, zb, zt, zs]


def laptop_open(m, x, y, z, w=3.6, d=2.4, h=2.2, color=7):
    """A thin laptop, open: a base with a keyboard well and a trackpad, and the lid standing at
    its back edge with a bezel, a menu bar, one app window and a dock. Screen faces +y."""
    m.box([x - w / 2, y - d / 2, z], [w, d, 0.14], color, lid=True)
    zt = z + 0.14
    m.outline([[x - w / 2 + 0.3, y - d / 2 + 0.3, zt], [x + w / 2 - 0.3, y - d / 2 + 0.3, zt], [x + w / 2 - 0.3, y + 0.1, zt], [x - w / 2 + 0.3, y + 0.1, zt]])
    m.marks([[[x - w / 2 + 0.4, yy, zt], [x + w / 2 - 0.4, yy, zt]] for yy in frange(y - d / 2 + 0.5, y, 0.2)])
    m.outline([[x - 0.6, y + 0.35, zt], [x + 0.6, y + 0.35, zt], [x + 0.6, y + d / 2 - 0.2, zt], [x - 0.6, y + d / 2 - 0.2, zt]])
    yl = y - d / 2
    m.box([x - w / 2, yl - 0.1, z], [w, 0.1, h + 0.14], color, round=0.1)
    m.outline([[x - w / 2 + 0.15, yl, zt + 0.15], [x + w / 2 - 0.15, yl, zt + 0.15], [x + w / 2 - 0.15, yl, zt + h - 0.15], [x - w / 2 + 0.15, yl, zt + h - 0.15]])
    m.marks([[[x - w / 2 + 0.15, yl, zt + h - 0.35], [x + w / 2 - 0.15, yl, zt + h - 0.35]]])
    m.outline([[x - 0.9, yl, zt + 0.6], [x + 0.8, yl, zt + 0.6], [x + 0.8, yl, zt + h - 0.6], [x - 0.9, yl, zt + h - 0.6]], "mid")
    m.dots([[x - 0.45 + k * 0.3, yl, zt + 0.32] for k in range(4)], r=0.07, tones=[1, 1, 1, 1], face="y")
