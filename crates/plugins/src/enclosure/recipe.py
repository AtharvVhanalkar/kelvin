import json, os, pathlib, re, struct, sys, tempfile

out = os.fdopen(os.dup(1), "wb")
os.dup2(2, 1)
runtime = tempfile.TemporaryDirectory(prefix="kelvin-case-")
os.environ.update(dict.fromkeys(("HOME", "USERPROFILE", "XDG_CACHE_HOME", "XDG_CONFIG_HOME",
                                "TEMP", "TMP", "TMPDIR", "LOCALAPPDATA", "APPDATA"), runtime.name))
tempfile.tempdir = runtime.name
sys.path.insert(0, str(pathlib.Path.cwd() / "packages"))
try:
    import cad
    if cad.__version__ != "0.11.30":
        sys.exit(78)
    import build123d as bd
    from cad.build123d import is_sound
except (ImportError, OSError):
    sys.exit(78)

FAR = 40.0
FIT = 0.15
AIR = 0.4
SCREWS = [(5, 9.5), (4, 7.6), (3, 6.2), (2.5, 5.2), (2, 4.4), (1.6, 3.6)]
LENGTHS = [4, 5, 6, 8, 10, 12, 14, 16, 18, 20, 25, 30, 35, 40, 45, 50, 60, 70, 80]
OUTWARD = {"left": (-1, 0, 0), "right": (1, 0, 0), "front": (0, -1, 0), "back": (0, 1, 0), "top": (0, 0, 1), "bottom": (0, 0, -1)}


class Refused(Exception):
    pass


p = json.load(sys.stdin)
t = p["thickness"]
notes = []
problems = []


def near(value):
    return round(float(value), 2) + 0.0


def corners(shape):
    b = shape.bounding_box()
    return [near(v) for v in (b.min.X, b.min.Y, b.min.Z, b.max.X, b.max.Y, b.max.Z)]


def many(shapes):
    shapes = [s for s in shapes if s is not None]
    return bd.Compound(shapes) if len(shapes) > 1 else shapes[0] if shapes else None


def solid(shape):
    parts = shape.solids()
    return parts[0] if len(parts) == 1 else bd.Compound(parts)


def less(shape, tools):
    tools = [s for tool in tools if tool is not None for s in tool.solids()]
    return solid(shape.cut(*tools)) if tools else shape


def plus(shape, others):
    others = [s for other in others if other is not None for s in other.solids()]
    if shape is None:
        shape, others = others[0], others[1:]
    return solid(shape.fuse(*others).clean()) if others else shape


def size_of(shape):
    return sum(s.volume for s in shape.solids()) if shape is not None else 0.0


def sound(shape):
    try:
        return is_sound(shape)
    except Exception:
        return shape.is_valid


def common(a, b):
    met = a.intersect(b)
    solids = [] if met is None else [s for one in (met if isinstance(met, (list, tuple)) else [met]) for s in one.solids()]
    volume = sum(s.volume for s in solids)
    return volume, (corners(bd.Compound(solids)) if volume > 1e-6 else None)


def block(x0, y0, z0, x1, y1, z1, r=0):
    if min(x1 - x0, y1 - y0, z1 - z0) < 0.01:
        raise Refused("a box needs its low corner first and its high corner last")
    at = bd.Pos((x0 + x1) / 2, (y0 + y1) / 2, z0)
    r = min(r, (x1 - x0) / 2 - 0.01, (y1 - y0) / 2 - 0.01)
    face = bd.RectangleRounded(x1 - x0, y1 - y0, r) if r > 0.01 else bd.Rectangle(x1 - x0, y1 - y0)
    return solid(bd.extrude(at * face, z1 - z0))


def tube(x, y, d, z0, z1, d2=None):
    if z1 - z0 < 0.01 or d <= 0:
        raise Refused("a cylinder needs a diameter and its lower z first")
    form = bd.Cylinder(d / 2, z1 - z0) if d2 is None or d2 == d else bd.Cone(d / 2, d2 / 2, z1 - z0)
    return solid(bd.Pos(x, y, (z0 + z1) / 2) * form)


class Outline:
    def __init__(self, given):
        self.rect = given.get("rect")
        if not self.rect and not given.get("circle"):
            wire = bd.Polyline(*[tuple(v) for v in given["points"]], close=True)
            self.face = bd.make_face(wire).face()
            if self.face.normal_at().Z < 0:
                self.face = -self.face
        self.known = {}
        self.round = given.get("circle")

    def grown(self, by, corner=None):
        key = (round(by, 4), corner)
        if key not in self.known:
            if self.rect:
                w, d, r = self.rect
                r = max(0.0, r + by) if corner is None else corner
                w, d = w + 2 * by, d + 2 * by
                if min(w, d) <= 0.2:
                    raise Refused("the outline is too small to shrink this far")
                r = min(r, min(w, d) / 2 - 0.01)
                self.known[key] = (bd.RectangleRounded(w, d, r) if r > 0.01 else bd.Rectangle(w, d)).face()
            elif self.round:
                if self.round / 2 + by < 0.1:
                    raise Refused("the outline is too small to shrink this far")
                self.known[key] = bd.Circle(self.round / 2 + by).face()
            else:
                made = self.face if abs(by) < 1e-6 else bd.offset(self.face, by, kind=bd.Kind.ARC if by > 0 else bd.Kind.INTERSECTION)
                faces = made.faces()
                if not faces:
                    raise Refused("the outline is too small to shrink this far")
                self.known[key] = max(faces, key=lambda f: f.area)
        return self.known[key]

    def slab(self, by, z0, z1, corner=None):
        return solid(bd.Pos(0, 0, z0) * bd.extrude(self.grown(by, corner), z1 - z0))

    def ridge(self, by, reach, z, half):
        low = bd.Pos(0, 0, z) * self.grown(by + reach)
        up = bd.extrude(low, half, taper=45)
        down = bd.extrude(low, -half, taper=45)
        return plus(up, [down])


outline = Outline(p["outline"])
shell = p["shell"]
x0, y0, x1, y1 = p["outline"]["box"]
wall, bottom, gap = shell["wall"], shell["floor"], shell["gap"]
seat = -t
floor = seat - shell["standoff"]
base_z = floor - bottom
rim = shell["rim"]
top = rim + bottom
levels = {"top": top, "rim": rim, "board": 0.0, "seat": seat, "floor": floor, "bottom": base_z}
reach = gap + wall
outside = [x0 - reach, y0 - reach, base_z, x1 + reach, y1 + reach, top]


def height(value):
    if isinstance(value, (int, float)):
        return float(value)
    found = re.fullmatch(r"\s*([a-z]+)\s*(?:([+-])\s*([\d.]+))?\s*", str(value))
    if not found or found[1] not in levels:
        raise Refused(f"{value!r} is not a height: use a number or {', '.join(levels)}, such as \"rim-2\"")
    return levels[found[1]] + (float(found[3]) if found[2] == "+" else -float(found[3]) if found[2] else 0.0)


def on_face(side, at, z_axis_out, face, start, end):
    n = OUTWARD[side]
    if side in ("top", "bottom"):
        plane = bd.Plane(origin=(at[0], at[1], outside[5] if side == "top" else outside[2]), x_dir=(1 if side == "top" else -1, 0, 0), z_dir=n)
    else:
        surface = {"left": outside[0], "right": outside[3], "front": outside[1], "back": outside[4]}[side]
        across = {"left": (0, -1, 0), "right": (0, 1, 0), "front": (1, 0, 0), "back": (-1, 0, 0)}[side]
        spot = (surface, at[0], at[1]) if side in ("left", "right") else (at[0], surface, at[1])
        plane = bd.Plane(origin=spot, x_dir=across, z_dir=n)
    placed = plane.offset(start) * face
    return bd.extrude(placed, amount=end - start, dir=n)


def profile(s):
    if "circle" in s:
        return bd.Circle(s["circle"] / 2)
    if "slot" in s:
        w, h = s["slot"]
        return bd.RectangleRounded(w, h, min(w, h) / 2 - 0.005)
    if "rect" in s:
        w, h = s["rect"]
        r = min(s.get("r", 0), w / 2 - 0.01, h / 2 - 0.01)
        return bd.RectangleRounded(w, h, r) if r > 0.01 else bd.Rectangle(w, h)
    if "hex" in s:
        return bd.RegularPolygon(s["hex"] / 2, 6, major_radius=False)
    if "text" in s:
        return bd.Text(s["text"], font_size=s.get("size", 6), font_style=bd.FontStyle.BOLD if s.get("bold") else bd.FontStyle.REGULAR)
    if "poly" in s:
        return bd.make_face(bd.Polyline(*[tuple(v) for v in s["poly"]], close=True))
    raise Refused("a shape on a face needs circle, slot, rect, hex, text or poly")


def shape(s, adding):
    if "on" in s:
        side = s["on"]
        at = list(s.get("at", [0, 0]))
        if side not in ("top", "bottom"):
            at[1] = height(at[1])
        face = profile(s)
        if s.get("turn"):
            face = bd.Rot(0, 0, s["turn"]) * face
        thick = bottom if side in ("top", "bottom") else wall
        deep = s.get("depth")
        if adding:
            made = on_face(side, at, 1, face, -min(0.4, thick / 2), 1.0 if deep is None else deep)
        else:
            made = on_face(side, at, 1, face, -(thick + 0.05 if deep is None else deep), 5.0)
    elif "box" in s:
        a, b, c, d, e, f = s["box"]
        made = block(a, b, height(c), d, e, height(f), s.get("r", 0))
    elif "cyl" in s:
        z = s["z"]
        made = tube(*s["cyl"], s["d"], height(z[0]), height(z[1]), s.get("d2"))
    elif "poly" in s:
        z = [height(v) for v in s["z"]]
        made = bd.Pos(0, 0, z[0]) * bd.extrude(profile(s), z[1] - z[0])
    elif "outline" in s:
        z = [height(v) for v in s["z"]]
        made = outline.slab(s["outline"], *z)
    else:
        raise Refused("a shape needs on, box, cyl, poly or outline")
    if "rotate" in s:
        middle = made.bounding_box().center()
        made = bd.Pos(*middle) * bd.Rot(*s["rotate"]) * bd.Pos(*[-v for v in middle]) * made
    if "move" in s:
        made = bd.Pos(*s["move"]) * made
    return made


def picked(piece, where):
    edges = piece.edges()
    box = piece.bounding_box()
    if where in ("top", "bottom"):
        z = box.max.Z if where == "top" else box.min.Z
        level = [e for e in edges if abs(e.bounding_box().min.Z - z) < 1e-3 and abs(e.bounding_box().max.Z - z) < 1e-3]
        faces = [f for f in piece.faces() if abs(f.bounding_box().min.Z - z) < 1e-3 and abs(f.bounding_box().max.Z - z) < 1e-3]
        rims = [e for f in faces for e in f.outer_wire().edges()]
        return [e for e in level if any(e.is_same(r) for r in rims)]
    if where == "upright":
        return [e for e in edges if e.geom_type == bd.GeomType.LINE and abs(e.tangent_at(0.5).Z) > 0.999
                and (abs(e.center().X - box.min.X) < 1e-2 or abs(e.center().X - box.max.X) < 1e-2)
                and (abs(e.center().Y - box.min.Y) < 1e-2 or abs(e.center().Y - box.max.Y) < 1e-2)]
    a, b, c, d, e, f = where
    c, f = height(c), height(f)
    def inside(edge):
        g = edge.bounding_box()
        return g.min.X >= a - 1e-3 and g.min.Y >= b - 1e-3 and g.min.Z >= c - 1e-3 and g.max.X <= d + 1e-3 and g.max.Y <= e + 1e-3 and g.max.Z <= f + 1e-3
    return [edge for edge in edges if inside(edge)]


def finish(piece, size, where, bevel=False):
    chosen = picked(piece, where)
    if not chosen:
        raise Refused(f"no edges match {where!r}")
    for part in (1.0, 0.6, 0.3):
        try:
            made = piece.chamfer(size * part, None, chosen) if bevel else piece.fillet(size * part, chosen)
            if made.volume > 0 and sound(made):
                if part < 1:
                    notes.append(f"the edge at {where} is {near(size * part)} mm, not {near(size)}: more does not fit")
                return solid(made)
        except Exception:
            continue
    raise Refused(f"an edge of {near(size)} mm does not fit at {where}")


def keepouts(z_low=None, z_high=None, only=None):
    found = []
    for name, a, b, c, d, e, f in p["parts"]:
        if only and not only(a, b, c, d, e, f):
            continue
        low, high = c if z_low is None else z_low, f if z_high is None else z_high
        if high - low > 0.02:
            found.append(block(a - AIR, b - AIR, low, d + AIR, e + AIR, high))
    return many(found)


def openings():
    cuts, slots, tabs, lips = [], [], [], []
    for o in p["openings"]:
        side, (along, z), (w, h) = o["side"], o["at"], o["size"]
        low, high = max(z - h / 2, floor), z + h / 2
        horizontal = side in ("front", "back")
        start = o["from"]
        end = {"left": outside[0], "right": outside[3], "front": outside[1], "back": outside[4]}[side] + (FAR if side in ("right", "back") else -FAR)
        def through(width, z0, z1, r=0.0, a=start, b=end):
            a, b = sorted((a, b))
            if not r:
                return block(along - width / 2, a, z0, along + width / 2, b, z1) if horizontal else block(a, along - width / 2, z0, b, along + width / 2, z1)
            face = bd.RectangleRounded(width, z1 - z0, min(r, width / 2 - 0.01, (z1 - z0) / 2 - 0.01))
            middle = (z0 + z1) / 2
            plane = bd.Plane(origin=(along, a, middle), x_dir=(1, 0, 0), z_dir=(0, 1, 0)) if horizontal else bd.Plane(origin=(a, along, middle), x_dir=(0, 1, 0), z_dir=(1, 0, 0))
            return solid(bd.extrude(plane * face, b - a))
        rounding = o.get("r", 0.8)
        if o["open"] or high > rim - 0.8:
            slots.append(through(w, low, rim + 1))
            if high < rim - 0.4:
                tabs.append(through(w - 2 * FIT, high, rim + 0.1))
        else:
            cuts.append(through(w, low, high, rounding))
        lips.append(through(w + 1.0, low, min(high + 0.5, rim - 0.01)))
    return cuts, slots, tabs, lips


def made_shell():
    corner = shell.get("corner")
    base = outline.slab(reach, base_z, rim, corner)
    lid = outline.slab(reach, rim, top, corner)
    edge = shell["edge"]
    if edge > 0.05:
        for piece, where in ((0, "bottom"), (1, "top")):
            try:
                if piece:
                    lid = finish(lid, min(edge, bottom * 0.9), where)
                else:
                    base = finish(base, min(edge, bottom * 1.3), where)
            except Refused as why:
                notes.append(f"the outside {where} edge stays sharp: {why}")
    inner = None if corner is None else max(0.0, corner - wall)
    base = less(base, [outline.slab(gap, floor, rim + 1, inner)])
    cuts, slots, tabs, lips = openings()
    under = keepouts(z_low=floor, only=lambda a, b, c, d, e, f: c < seat - 0.05)
    over = keepouts(z_high=rim, only=lambda a, b, c, d, e, f: f > 0.05)
    holes = p["holes"]
    join = shell["join"]
    lip = min(3.0, max(1.2, rim - 1.0))
    thin = 1.2
    ring = outline.slab(gap - FIT, rim - lip, rim + 0.1, None if inner is None else max(0.0, inner - FIT))
    ring = less(ring, [outline.slab(gap - FIT - thin, rim - lip - 1, rim + 1)])
    stands, bores, presses, taps = [], [], [], []
    screws = []
    for x, y, d in holes:
        size, head = next((s for s in SCREWS if s[0] <= d - 0.1), (None, None))
        wide = d + 3.0
        stands.append(tube(x, y, wide, floor - 0.1, seat))
        if join == "screws" and size:
            sunk = base_z + max(0.0, min(size + 0.2, bottom + shell["standoff"] - 1.5))
            stands.append(tube(x, y, max(wide, head + 2.4), floor - 0.1, min(sunk + 1.2, seat)))
            bores += [tube(x, y, size + 0.4, base_z - 1, seat + 1), tube(x, y, head, base_z - 1, sunk)]
            presses.append(tube(x, y, wide, 0.05, rim + 0.1))
            depth = min(rim + bottom - 1.0, 0.05 + size * 4)
            taps.append(tube(x, y, size * 0.84, -0.5, depth))
            fits = [n for n in LENGTHS if n <= depth - sunk - 0.5 and n >= -sunk + 1.2 * size]
            if fits:
                screws.append([size, fits[-1]])
            else:
                problems.append(f"no stock M{size} screw holds the lid at [{near(x)}, {near(y)}]: change standoff or headroom")
        else:
            stands.append(tube(x, y, d - 0.3, seat - 0.1, seat + t + 0.8))
            presses.append(tube(x, y, wide, 0.1, rim + 0.1))
            taps.append(tube(x, y, d + 0.3, -0.5, min(1.6, rim)))
    if not holes:
        stands.append(less(outline.slab(gap + 0.1, floor - 0.1, seat), [outline.slab(-1.2, floor - 1, seat + 1)]))
        presses.append(less(outline.slab(gap - FIT, 0.1, rim - lip + 0.1), [outline.slab(-1.0, 0, rim)]))
    stand = less(plus(None, stands), [under])
    press = plus(None, presses)
    inside = [less(ring, lips + [over])] + [less(press, lips + [over])]
    if join == "snap":
        z = rim - lip + 0.8
        zones = []
        w, d = x1 - x0, y1 - y0
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        for extra in (0.0, 0.6):
            zones.append([block(cx - w * 0.18 - extra, y0 - reach, z - 2, cx + w * 0.18 + extra, y1 + reach, z + 2),
                          block(x0 - reach, cy - d * 0.18 - extra, z - 2, x1 + reach, cy + d * 0.18 + extra, z + 2)])
        bump = outline.ridge(gap - FIT, 0.55, z, 0.55)
        bump = less(bump, [outline.slab(gap - FIT - thin, z - 2, z + 2)])
        dent = outline.ridge(gap - 0.02, 0.6, z, 0.6)
        cut = lambda shape, zone: many([s for tool in zone for s in (shape.intersect(tool) or bd.Compound([])).solids()])
        ideal = cut(bump, zones[0])
        held = less(ideal, lips + [over])
        if size_of(held) < 0.6 * size_of(ideal):
            held = less(bump, lips + [over])
        else:
            dent = cut(dent, zones[1])
        if size_of(held) < 0.6 * size_of(ideal):
            problems.append("the openings and parts leave too little wall for the lid to snap into: use screws, a larger gap or fewer openings")
        inside.append(held)
        base = less(base, [dent])
    base = less(plus(base, [stand]), bores + cuts + slots)
    fixed = [less(tab_piece, [outline.slab(gap, base_z - 1, rim)]) for tab_piece in (solid(tab & outline.slab(reach, base_z, rim + 1, corner)) for tab in tabs)]
    lid = less(plus(lid, inside + fixed), taps)
    if screws:
        sizes = sorted(set(map(tuple, screws)))
        report["screws"] = [f"{sum(1 for s in screws if tuple(s) == one)} × M{one[0]:g}×{one[1]}" for one in sizes]
    return {"base": base, "lid": lid}


def loose(name, piece):
    solids = sorted(piece.solids(), key=lambda s: -s.volume)
    if not solids:
        problems.append(f"{name} is empty")
        return None
    crumbs = [s for s in solids[1:] if s.volume < 3.0]
    for s in solids[1:]:
        if s.volume >= 3.0:
            problems.append(f"{name} is in {len(solids) - len(crumbs)} pieces: a loose one at {corners(s)}")
            break
    kept = [s for s in solids if s.volume >= 3.0] or solids[:1]
    return solid(bd.Compound(kept)) if len(kept) > 1 else kept[0]


report = {}
try:
    pieces = made_shell() if shell["on"] else {}
    for name, steps in p["pieces"].items():
        made = pieces.get(name)
        for number, step in enumerate(steps, 1):
            try:
                if "add" in step:
                    made = plus(made, [shape(s, True) for s in step["add"]])
                elif made is None:
                    raise Refused("a new piece starts with add")
                elif "cut" in step:
                    made = less(made, [shape(s, False) for s in step["cut"]])
                elif "keep" in step:
                    made = solid(made & plus(None, [shape(s, True) for s in step["keep"]]))
                elif "round" in step:
                    made = finish(made, step["round"], step.get("where", "top"))
                elif "bevel" in step:
                    made = finish(made, step["bevel"], step.get("where", "top"), True)
            except Refused as why:
                raise Refused(f"{name}, step {number}: {why}")
            except Exception as why:
                raise Refused(f"{name}, step {number} cannot be made: {type(why).__name__} {str(why)[:160]}")
        if made is not None:
            pieces[name] = made
    pieces = {name: made for name, made in ((name, loose(name, made)) for name, made in pieces.items()) if made is not None}
    if not pieces:
        raise Refused("nothing to build: leave shell on, or add shapes to a piece")
    names = list(pieces)
    for name in names:
        if not sound(pieces[name]):
            problems.append(f"{name} is not a sound solid")
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            volume, where = common(pieces[a], pieces[b])
            if volume > 0.05:
                problems.append(f"{a} and {b} overlap by {near(volume)} mm³ at {where}")
    ways = []
    for o in p["openings"]:
        if not o.get("part"):
            continue
        (along, z), (w, h) = o["at"], o["plug"]
        a, b = o["face"], {"left": outside[0], "right": outside[3], "front": outside[1], "back": outside[4]}[o["side"]] + (20 if o["side"] in ("right", "back") else -20)
        a, b = sorted((a, b))
        way = block(along - w / 2, a, z - h / 2, along + w / 2, b, z + h / 2) if o["side"] in ("front", "back") else block(a, along - w / 2, z - h / 2, b, along + w / 2, z + h / 2)
        for name in names:
            volume, where = common(pieces[name], way)
            if volume > 0.05:
                problems.append(f"{name} blocks the plug of {o['part']} at {where}")
    if "base" in pieces and p["drops"]:
        path = [("the board", less(outline.slab(0, seat + 0.01, rim + 1), [tube(x, y, d, seat - 1, rim + 2) for x, y, d in p["holes"]]))]
        path += [(name, block(a + 0.05, b + 0.05, max(c, floor), d - 0.05, e - 0.05, rim + 1)) for name, a, b, c, d, e, f in p["parts"] if a < x0 or b < y0 or d > x1 or e > y1]
        for name, way in path:
            volume, where = common(pieces["base"], way)
            if volume > 0.5:
                problems.append(f"{name} cannot be lowered into the base: it hits {where}")
except Refused as why:
    out.write(struct.pack("<I", 0) + json.dumps({"error": str(why)}).encode())
    out.close()
    sys.exit(0)

files = []
blobs = []
report.update({
    "pieces": {name: {"box": corners(made), "grams": near(made.volume * 1.24e-3)} for name, made in pieces.items()},
    "levels": {name: near(z) for name, z in levels.items()} if shell["on"] else None,
    "notes": notes, "problems": problems,
})
cx, cy = p["center"]
colors = {"base": bd.Color(0.20, 0.22, 0.25), "lid": bd.Color(0.60, 0.60, 0.58)}
with tempfile.TemporaryDirectory() as folder:
    for name, made in pieces.items():
        placed = bd.Pos(cx, cy, t / 2) * made
        placed.color = colors.get(name, bd.Color(0.93, 0.45, 0.20))
        placed.label = name
        flat = bd.Rot(180, 0, 0) * made if name == "lid" else made
        b = flat.bounding_box()
        flat = bd.Pos(-b.center().X, -b.center().Y, -b.min.Z) * flat
        for ext, export, item in (("step", bd.export_step, placed), ("stl", bd.export_stl, flat)):
            path = pathlib.Path(folder) / f"{name}.{ext}"
            if not export(item, str(path)):
                sys.exit(1)
            files.append([f"{name}.{ext}", path.stat().st_size])
            blobs.append(path.read_bytes())
report["files"] = files
head = json.dumps(report).encode()
out.write(struct.pack("<I", len(head)) + head)
for blob in blobs:
    out.write(blob)
out.close()
