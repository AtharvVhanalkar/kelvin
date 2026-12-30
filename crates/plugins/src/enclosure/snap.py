def snaps(base, inside):
    process = p["snap_process"]
    stock, limit, modulus, friction = {
        "fdm": ("PC/ABS, flat layers", 0.009, 1800, 0.35),
        "nylon": ("unfilled dry PA6", 0.016, 1600, 0.30),
        "molded": ("PC/ABS", 0.015, 2100, 0.35),
    }[process]
    length, thickness, width, bite = 12.0, 1.2, 3.2, 0.45
    air = max(FIT, 0.3 if process == "fdm" else 0.2)
    strain = 1.5 * bite * thickness / length**2
    force = modulus * width * thickness**3 * bite / (4 * length**3)
    def push(angle):
        slope = math.tan(math.radians(angle))
        return near(force * (friction + slope) / (1 - friction * slope))
    notes.append(f"Hook estimates for {stock}: {100*limit:g}% strain limit, {modulus} MPa, friction {friction}. Check a sample in your grade.")
    if process == "fdm":
        notes.append("Print the lid face down. Remove supports from the slots behind the hooks.")
    if not p["permanent"]:
        notes.append("Press each hook through its window while lifting the lid.")
    hooks = report["hooks"] = []
    if gap < 2.8 or rim < 5.0 or wall < bite + air + 0.5:
        problems.append("Hooks need gap 2.8, rim 5 and wall 1.3 mm or more. Increase gap, headroom or wall.")
        return base, inside
    z = rim - 2.4
    low, high = z - width / 2, z + width / 2
    root = block(-3, -air - thickness - 0.6, low, 0, -air, high)
    arm = block(-0.1, -air - thickness, low, length + 1.5, -air, high)
    beam = plus(root, [arm])
    inner = [e for e in beam.edges() if abs(e.center().X) < 1e-5 and abs(e.center().Y + air + thickness) < 1e-5 and abs(e.length - width) < 1e-5]
    beam = plus(solid(bd.fillet(inner, 0.55)), [block(-3, -air - thickness - 0.6, high - 0.1, 0, -air, rim + crown + 0.1)])
    lead, back = 30, 55
    rise = (bite + air) / math.tan(math.radians(back))
    fall = (bite + air) / math.tan(math.radians(lead))
    profile = bd.Polygon((-air, z - fall), (bite, z), (-air, z + rise), align=None)
    nose = bd.Pos(length - 1.5, 0, 0) * bd.extrude(bd.Plane.YZ * profile, 3)
    hook = plus(beam, [nose])
    pocket = block(length - 1.5 - air, -0.1, z - fall - air,
                   length + 1.5 + air, bite + air if p["permanent"] else wall + 1,
                   z + bite / math.tan(math.radians(back)) + 0.08)
    clear = block(-3.6, -2.55, 0, length + 2.2, 0.1, rim + 0.01)
    trims, windows, arms = [], [], []
    sides = (("back", 0, y1 + gap, x0, x1), ("front", 180, -y0 + gap, -x1, -x0),
             ("left", 90, -x0 + gap, y0, y1), ("right", -90, x1 + gap, -y1, -y0))
    for side, angle, edge, start, end in sides:
        sign = 1 if side in ("back", "left") else -1
        safe = max(1, (corner or 0) - reach + 1)
        span = end - start - 2 * safe
        if span < 18:
            continue
        rot = bd.Rot(0, 0, angle)
        count = min(8, math.ceil(span / 65))
        used = []
        for i in range(count):
            mid = start + safe + (i + 0.5) * span / count
            for delta in range(int(min(span, 65)) + 1):
                center = mid + (-1 if delta % 2 else 1) * math.ceil(delta / 2)
                if min(center - start, end - center) < safe + 9 or any(abs(center - v) < 19 for v in used):
                    continue
                if any(o["side"] == side and abs(sign * center - o["at"][0]) < 10 + max(o["size"][0], o["plug"][0]) / 2 for o in p["openings"]):
                    continue
                at = center - 5.3
                pose = rot * bd.Pos(at, edge, 0)
                a,b,_,d,e,_ = corners(pose * clear)
                if any(x < d + AIR and u > a - AIR and y < e + AIR and v > b - AIR for _,x,y,_,u,v,_ in p["parts"]):
                    continue
                if any(a-2-r/2 < x < d+2+r/2 and b-2-r/2 < y < e+2+r/2 for x,y,r in p["holes"]):
                    continue
                if not outline.rect:
                    wall_strip = pose * block(-3, 0, low, length + 2, 0.8, high)
                    if size_of(less(wall_strip, [base])) > 0.001 or size_of((pose * hook) & base) > 2:
                        continue
                used.append(center)
                trims.append(pose * clear)
                windows.append(pose * pocket)
                arms.append(pose * hook)
                along = near(sign * (at + length))
                hooks.append(dict(side=side, at=[along, near(z)], used_pct=near(100 * strain / limit),
                                  close_n=push(lead), hold_n=push(back), gap=0.08))
                if strain > limit:
                    problems.append(f"{side} hook at {along} mm exceeds the strain limit. Use molded plastic or screws.")
                break
    if len({h["side"] for h in hooks}) < 2:
        problems.append("Too little straight wall for hooks on two sides. Move openings, enlarge the case or use screws.")
    return less(base, windows), [less(piece, trims) for piece in inside] + arms
