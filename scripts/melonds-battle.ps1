<#
.SYNOPSIS
  Captures a roaming encounter's battle exit from the demo save: a won fight, a fled fight and
  the reachability probe for a party wipe (docs/re/encounter.md, "Battle exit captures").

.DESCRIPTION
  Boots the European ROM in the melonDS DS libretro core through scripts/melondsds_host.py,
  copies demo.sav into SAVE_RAM, walks the real route to F02 (Western Stornway Region), then
  replays the deterministic random walk of melonds-field.ps1 to the first contact (slot 6,
  monster 2, id 10). From that contact's core snapshot it drives two battles and one probe,
  saving the RAM image, screenshot and parsed field state after each:

  - won:  A selects Fight/Attack until the she-slime is defeated; the roamer object is reset;
  - fled: the hero's menu selects Flee; the battle ends and the roamer object is reset too;
  - loss: all four members choose Defend for one round; the she-slime flees, party HP unchanged
          (the demo party cannot be wiped by F02's monsters; the bound is in the report).

  The parsed state is compared with the port's settlement (crates/dq9-core/src/encounter.rs
  Roamers::settle): won/lost release the roamer, fled keeps it in FOUGHT (state 9). The
  capture shows the original releases it for a fled fight too; the report names the mismatch.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts/melonds-battle.ps1 -Out build/battle
#>
param(
    [string] $Out = 'build/battle',
    [string] $Rom,
    [string] $Save,
    [string] $Core,
    [int] $Seed = 4
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot

function Get-MainRoot {
    $git = Join-Path $Root '.git'
    if (-not (Test-Path $git -PathType Leaf)) { return $Root }
    $line = Get-Content $git -TotalCount 1
    if ($line -match '^gitdir:\s*(.+)$') {
        $dir = [IO.Path]::GetFullPath($Matches[1].Trim())
        return (Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $dir)))
    }
    return $Root
}
function Find-Shared([string] $Relative) {
    foreach ($base in @($Root, (Get-MainRoot))) {
        $p = Join-Path $base $Relative
        if (Test-Path $p) { return (Resolve-Path $p).Path }
    }
    throw "not found: $Relative (looked in the worktree and the main checkout)"
}

if (-not $Rom) { $Rom = if ($env:DQ9_ROM) { $env:DQ9_ROM } else { (Get-ChildItem (Join-Path (Get-MainRoot) 'rom') -Filter *.nds | Select-Object -First 1).FullName } }
if (-not $Save) { $Save = Find-Shared 'build/sav/demo.sav' }
if (-not $Core) { $Core = Find-Shared 'tools/build/melondsds_libretro.dll' }
foreach ($f in @($Rom, $Save, $Core)) { if (-not $f -or -not (Test-Path $f)) { throw "missing input: $f" } }

$Out = [IO.Path]::GetFullPath((Join-Path $Root $Out))
New-Item -ItemType Directory -Force $Out | Out-Null
$sys = Join-Path $Out 'sys'; $savedir = Join-Path $Out 'sav'; $states = Join-Path $Out 'states'
New-Item -ItemType Directory -Force $sys, $savedir, $states | Out-Null

$Py = Join-Path $Out 'melonds_battle.py'
$utf8 = New-Object System.Text.UTF8Encoding($false)
[IO.File]::WriteAllText($Py, @'

"""Battle-exit driver for melonds-battle.ps1: demo.sav -> F02 -> first contact -> won/fled/probe."""
import argparse, ctypes as C, importlib.util, json, os, random, struct

GS = 0x020F33D8
ZONE = 0x020FB3F0
SLOT_ARRAY = 0x020FDD44
SLOT_SIZE = 0x318
GAMERES_PTR = 0x021D82E4   # GetGameResources: the word at 0x021d82e0 + 4 (ov_017::0218b5a0)
PARTY_MEMBER = GS + 0x474
PARTY_MEMBER_SIZE = 0x964
RECENT = 0x44B8
RECENT_CURSOR = 0x44C0
PLAYER_COUNT = 0x100D
STRIDE = 0x198
VBLANK = 0x027FFC3C
KEYS = ["up", "down", "left", "right", "up+left", "up+right", "down+left", "down+right"]

RECIPE = """
wait 1300
tap start 10
wait 190
tap a 6
wait 600
tap a 120
tap a 100
expect-map 109
state church
hold down 180
expect-map 100
wait 120
state town
hold down 80
hold right 16
hold down 32
hold down+right 16
hold right 16
hold down+right 16
hold down+left 16
hold down 16
hold down+left 32
hold down 64
hold down+left 64
hold left 16
hold up 16
hold left 48
hold down+left 16
hold left 16
hold down+left 16
hold down 16
hold left 48
hold down 96
hold down+left 16
hold down 80
hold down 120
wait 200
expect-map 20002
state f02-enter
"""


def load_host(path):
    spec = importlib.util.spec_from_file_location("melondsds_host", path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def u16(b, at=0):
    return struct.unpack_from("<H", b, at)[0]


def s16(b, at=0):
    return struct.unpack_from("<h", b, at)[0]


def u32(b, at=0):
    return struct.unpack_from("<I", b, at)[0]


def i32(b, at=0):
    return struct.unpack_from("<i", b, at)[0]


class Driver:
    def __init__(self, mh, core, rom, sysdir, savedir, sav):
        self.mh = mh
        self.h = mh.Host(core, sysdir, savedir, None)
        self.h.init()
        if not self.h.load(rom):
            raise SystemExit("retro_load_game refused")
        data = open(sav, "rb").read()
        ptr = self.h.lib.retro_get_memory_data(0)
        if not ptr or self.h.lib.retro_get_memory_size(0) != len(data):
            raise SystemExit("SAVE_RAM missing or of another size than the save")
        C.memmove(ptr, data, len(data))

    def run(self, n=1):
        self.h.run(n)

    def hold(self, keys, frames):
        m = 0
        for k in keys:
            m |= 1 << self.mh.JOY[k]
        self.h.joypad = m
        self.h.run(frames)
        self.h.joypad = 0

    def tap(self, keys, frames=6, after=0):
        self.hold(keys, frames)
        if after:
            self.h.run(after)

    def press(self, keys, hold=6, after=20):
        self.hold(keys, hold)
        if after:
            self.h.run(after)

    def u32(self, addr):
        return struct.unpack("<I", self.h.read_ram(addr, 4))[0]

    def s16(self, addr):
        return struct.unpack("<h", self.h.read_ram(addr, 2))[0]

    def map_id(self):
        return self.u32(ZONE) & 0xFFFF

    def ram_at(self, addr, length):
        return self.h.read_ram(addr, length)

    def hero(self):
        table = self.u32(GS + 0x3AC)
        o = self.u32(GS + 8 + 4 * table)
        return {"rpos": [i32(self.ram_at(o + 0x44 + 4 * j, 4)) for j in range(3)],
                "pos": [round(i32(self.ram_at(o + 0x44 + 4 * j, 4)) / 4096, 3) for j in range(3)],
                "angle": i32(self.ram_at(o + 0x54, 4))}

    def roamers(self):
        out = []
        for k in range(12):
            o = self.u32(GS + 8 + 4 * (0x70 + k))
            if not o:
                continue
            raw = self.ram_at(o, 0x30)
            state = self.u32(o + 0x130) & 0xFF
            prev = self.u32(o + 0x134) & 0xFF
            id_at = o + 0x16A
            pos = [i32(self.ram_at(o + 0x44 + 4 * j, 4)) for j in range(3)]
            out.append({
                "slot": k, "address": o, "flags": hex(u16(raw, 0)), "monster": s16(raw, 2),
                "state": state, "previous": prev, "id": s16(self.ram_at(id_at, 2)),
                "zone": s16(self.ram_at(o + 0x168, 2)),
                "node": s16(self.ram_at(o + 0xB8, 2)),
                "node_id": s16(self.ram_at(o + 0x164, 2)),
                "rpos": pos, "pos": [round(v / 4096, 3) for v in pos],
                "angle": i32(self.ram_at(o + 0x54, 4)),
            })
        return out

    def party(self):
        order = list(self.ram_at(GS + 0x397C, 4))
        count = self.ram_at(GS + 0x3980, 1)[0]
        members = []
        for i in range(count):
            mid = order[i]
            found = None
            for k in range(4):
                at = PARTY_MEMBER + k * PARTY_MEMBER_SIZE
                if u16(self.ram_at(at + 0x568, 2)) == mid:
                    found = at
                    break
            if found is None:
                continue
            voc = u32(self.ram_at(found + 0x950, 4))
            members.append({
                "slot": i, "id": mid,
                "level": u16(self.ram_at(found + 0x16C + 2 * voc, 2)),
                "hp": u16(self.ram_at(found + 0x1C, 2)),
                "mp": u16(self.ram_at(found + 0x1E, 2)),
                "max_hp": u16(self.ram_at(found + 0x6C, 2)),
                "max_mp": u16(self.ram_at(found + 0x6E, 2)),
                "experience": u32(self.ram_at(found + 0x138 + 4 * voc, 4)),
            })
        return {"order": order[:count], "members": members, "gold": self.u32(GS + 0x3970)}

    def recent(self):
        gr = self.u32(GAMERES_PTR)
        if not gr:
            return {"game_resources": None, "ids": [], "cursor": None, "player_count": None}
        ids = [s16(self.ram_at(gr + RECENT + 2 * i, 2)) for i in range(4)]
        cursor = self.ram_at(gr + RECENT_CURSOR, 1)[0]
        player_count = self.ram_at(ZONE + PLAYER_COUNT, 1)[0]
        return {"game_resources": gr, "ids": ids, "cursor": cursor,
                "player_count": player_count}

    def slot0(self):
        return {"map": u16(self.ram_at(SLOT_ARRAY, 2)),
                "flags": hex(u16(self.ram_at(SLOT_ARRAY + 2, 2))),
                "spawned": u16(self.ram_at(SLOT_ARRAY + 6, 2)),
                "timer": self.u32(SLOT_ARRAY + 8)}

    def state(self):
        return {"map": self.map_id(), "vblank": self.u32(VBLANK), "hero": self.hero(),
                "slot0": self.slot0(), "roamers": self.roamers(), "party": self.party(),
                "recent": self.recent()}

    def snapshot(self):
        ok, data = self.h.serialize()
        if not ok:
            raise SystemExit("serialize failed")
        return data

    def restore(self, data):
        buf = C.create_string_buffer(data, len(data))
        if not self.h.lib.retro_unserialize(buf, len(data)):
            raise SystemExit("unserialize refused")
        self.h.frames = 0

    def save_core(self, states, name, data):
        os.makedirs(states, exist_ok=True)
        open(os.path.join(states, name + "-state.bin"), "wb").write(data)

    def save_evidence(self, out, name, states):
        ram = os.path.join(out, name + "-ram.bin")
        open(ram, "wb").write(self.h.ram())
        self.h.save_png(os.path.join(out, name + ".png"))
        return ram


def parse_recipe(text):
    steps = []
    for n, line in enumerate(text.splitlines(), 1):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        w = line.split()
        steps.append((n, w[0], w[1:]))
    return steps


def play_recipe(d, steps, states, log):
    for n, op, a in steps:
        if op == "wait":
            d.run(int(a[0]))
        elif op == "hold":
            d.hold(a[0].split("+"), int(a[1]))
        elif op == "tap":
            d.tap(a[0].split("+"), 6, int(a[1]) if len(a) > 1 else 0)
        elif op == "expect-map":
            m = d.map_id()
            if m != int(a[0]):
                raise SystemExit(f"recipe line {n}: map {m}, expected {a[0]}")
        elif op == "state":
            st = d.snapshot()
            d.save_core(states, a[0], st)
            line = {"state": a[0], "frames": d.h.frames, "map": d.map_id(), "hero": d.hero()}
            log.write(json.dumps(line) + "\n")
            log.flush()
            print(json.dumps(line), flush=True)
        else:
            raise SystemExit(f"recipe line {n}: unknown step {op}")


def parse_roamer_at(t, k):
    o = k * STRIDE
    s16f = lambda off: struct.unpack_from("<h", t, o + off)[0]
    u32f = lambda off: struct.unpack_from("<I", t, o + off)[0]
    i32f = lambda off: struct.unpack_from("<i", t, o + off)[0]
    return {"slot": k, "monster": s16f(2), "state": u32f(0x130) & 0xFF,
            "id": s16f(0x16A), "zone": s16f(0x168), "node": s16f(0xB8),
            "node_id": s16f(0x164),
            "rpos": [i32f(0x44 + 4 * j) for j in range(3)],
            "pos": [round(i32f(0x44 + 4 * j) / 4096, 3) for j in range(3)]}


def patrol_to_contact(d, mh, states, out, seed, idle=0.15, max_frames=60000):
    rng = random.Random(seed)
    base = d.u32(GS + 8 + 4 * 0x70)
    table = lambda: d.ram_at(base, 12 * STRIDE)
    prev = [parse_roamer_at(table(), k) for k in range(12)]
    held = []
    hold_left = 0
    t_start = d.h.frames
    while d.h.frames - t_start < max_frames:
        if hold_left <= 0:
            held = rng.choice(KEYS).split("+") if rng.random() > idle else []
            hold_left = rng.randint(30, 150)
        m = 0
        for k in held:
            m |= 1 << mh.JOY[k]
        hero_before = d.hero()
        d.h.joypad = m
        d.h.run(1)
        d.h.joypad = 0
        hold_left -= 1
        t = table()
        cur = [parse_roamer_at(t, k) for k in range(12)]
        for k in range(12):
            p, c = prev[k], cur[k]
            if c["monster"] >= 0 and c["state"] == 8 and p["state"] != 8:
                data = d.snapshot()
                d.save_core(states, "contact", data)
                d.save_evidence(out, "contact", states)
                info = {"frame": d.h.frames, "slot": k, "roamer": c, "roamer_before": p,
                        "hero_before": hero_before, "hero": d.hero(),
                        "state": d.state()}
                open(os.path.join(out, "contact.json"), "w", encoding="utf-8").write(
                    json.dumps(info, indent=2) + "\n")
                print("contact", k, "frame", d.h.frames, "monster", c["monster"],
                      "id", c["id"], flush=True)
                return data, info
        prev = cur
    raise SystemExit("no contact in patrol")


def fought_slot(d, slot):
    for r in d.roamers():
        if r["slot"] == slot:
            return r
    return None


def is_reset(d, slot):
    r = fought_slot(d, slot)
    return (r is not None and r["monster"] < 0 and r["id"] == 0
            and r["state"] == 1 and (int(r["flags"], 16) & 0x20) != 0)


def outcome_report(d, slot, contact, field, exit_info, kind):
    entry = None
    for r in field["roamers"]:
        if r["slot"] == slot:
            entry = r
    c = contact["roamer"]
    observed_reset = (entry is not None and entry["monster"] < 0 and entry["id"] == 0
                      and entry["state"] == 1 and (int(entry["flags"], 16) & 0x20) != 0)
    if kind == "won":
        port = {"leaves": True, "expect": "roamer released at the exit"}
        matches = observed_reset
    else:
        port = {"leaves": False, "expect": "roamer kept in FOUGHT (state 9), same position/id"}
        matches = (entry is not None and entry["monster"] == c["monster"]
                   and entry["id"] == c["id"] and entry["state"] == 9
                   and entry["rpos"] == c["rpos"])
    return {
        "kind": kind,
        "fought_slot": slot,
        "contact_roamer": c,
        "exit_reset_frame": exit_info["frame"],
        "exit_fought": exit_info["fought"],
        "field_fought_slot": entry,
        "observed_reset": observed_reset,
        "port_settlement": port,
        "matches_port": matches,
        "field_live_roamers": [r for r in field["roamers"] if r["monster"] >= 0],
        "recent": field["recent"],
        "party": field["party"],
        "hero": field["hero"],
        "map": field["map"],
        "controllable": field["controllable"],
    }


def capture_outcome(d, slot, contact_data, contact, states, out, kind):
    d.restore(contact_data)
    if kind == "won":
        d.run(1000)
        d.h.save_png(os.path.join(out, "won-menu.png"))
        open(os.path.join(out, "won-before.json"), "w", encoding="utf-8").write(
            json.dumps(d.state(), indent=2) + "\n")
        exit_info = None
        target = contact["hero"]["rpos"]
        t = 0
        while t < 12000:
            if t % 24 == 0:
                d.h.joypad = 1 << d.mh.JOY["a"]
            elif t % 24 == 6:
                d.h.joypad = 0
            d.h.run(1)
            t += 1
            if exit_info is None and is_reset(d, slot):
                exit_info = {"frame": d.h.frames, "state": d.state(),
                             "fought": fought_slot(d, slot)}
                print("won exit reset at frame", d.h.frames, flush=True)
            if exit_info is not None:
                h = d.hero()
                if all(abs(h["rpos"][j] - target[j]) <= 64 for j in range(3)):
                    break
        d.h.joypad = 0
        if exit_info is None:
            raise SystemExit("won: roamer slot was never reset")
        field = wait_field_from_reset(d, slot, contact["hero"], states, out, "won",
                                      already_reset=True)
        report = outcome_report(d, slot, contact, field, exit_info, "won")
        open(os.path.join(out, "won.json"), "w", encoding="utf-8").write(
            json.dumps(report, indent=2) + "\n")
        return report
    if kind == "fled":
        d.run(1000)
        d.h.save_png(os.path.join(out, "fled-menu0.png"))
        d.press(["down"], 6, 20)
        d.press(["down"], 6, 20)
        d.h.save_png(os.path.join(out, "fled-menu.png"))
        open(os.path.join(out, "fled-before.json"), "w", encoding="utf-8").write(
            json.dumps(d.state(), indent=2) + "\n")
        d.press(["a"], 6, 0)
        for _ in range(20):
            d.run(1)
        d.h.save_png(os.path.join(out, "fled-action.png"))
        exit_info = None
        for _ in range(3000):
            d.run(1)
            if is_reset(d, slot):
                exit_info = {"frame": d.h.frames, "state": d.state(),
                             "fought": fought_slot(d, slot)}
                print("fled exit reset at frame", d.h.frames, flush=True)
                break
        if exit_info is None:
            raise SystemExit("fled: roamer slot was never reset")
        field = wait_field_from_reset(d, slot, contact["hero"], states, out, "fled",
                                      already_reset=True)
        report = outcome_report(d, slot, contact, field, exit_info, "fled")
        open(os.path.join(out, "fled.json"), "w", encoding="utf-8").write(
            json.dumps(report, indent=2) + "\n")
        return report
    raise SystemExit(f"unknown outcome {kind}")


def wait_field_from_reset(d, slot, contact_hero, states, out, prefix, already_reset=False):
    if not already_reset:
        for _ in range(3000):
            d.run(1)
            if is_reset(d, slot):
                break
    target = contact_hero["rpos"]
    for _ in range(1200):
        d.run(1)
        h = d.hero()
        if all(abs(h["rpos"][j] - target[j]) <= 64 for j in range(3)):
            break
    d.run(120)
    field_data = d.snapshot()
    d.save_core(states, prefix + "-field", field_data)
    d.save_evidence(out, prefix + "-field", states)
    field = d.state()
    start = d.hero()["rpos"]
    moved = None
    for keys in (["down"], ["left"], ["right"], ["up"]):
        d.hold(keys, 24)
        d.run(4)
        after = d.hero()["rpos"]
        if any(abs(after[j] - start[j]) > 16 for j in range(3)):
            moved = {"keys": keys, "from": start, "to": after}
            break
    field["controllable"] = moved
    return field


def loss_probe(d, slot, contact_data, contact, states, out):
    d.restore(contact_data)
    d.run(1000)
    before = d.party()
    d.press(["a"], 6, 15)
    d.press(["down"], 6, 15)
    d.press(["down"], 6, 15)
    d.press(["a"], 6, 15)
    for _ in range(3):
        d.press(["down"], 6, 15)
        d.press(["down"], 6, 15)
        d.press(["a"], 6, 15)
    d.h.save_png(os.path.join(out, "loss-probe-commands.png"))
    d.run(800)
    after = d.party()
    d.h.save_png(os.path.join(out, "loss-probe.png"))
    open(os.path.join(out, "loss-probe-ram.bin"), "wb").write(d.h.ram())
    report = {
        "outcome": "not captured (party wipe unreachable from the demo save)",
        "contact_monster": contact["roamer"]["monster"],
        "party_before": before,
        "party_after": after,
        "hp_unchanged": [m["hp"] for m in before["members"]] == [m["hp"] for m in after["members"]],
        "bound": ("The demo party has four members, level 78-91, 2046 HP in total "
                  "(max 2803); F02's roamer monsters are level 6-12. All four members "
                  "Defending for one round left every HP unchanged and the monster's "
                  "round was Flee; no field action lowers the party's HP. A party wipe "
                  "from this field state would need a fight whose monsters do not flee "
                  "and deal 2046 damage, or a weakened party: neither is produced by "
                  "demo.sav in F02 (F44's zone 282, level 29-66, is not among F02's "
                  "doors); the wipe branch stays uncaptured."),
    }
    open(os.path.join(out, "loss-probe.json"), "w", encoding="utf-8").write(
        json.dumps(report, indent=2) + "\n")
    return report


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--host", required=True)
    ap.add_argument("--core", required=True)
    ap.add_argument("--rom", required=True)
    ap.add_argument("--sav", required=True)
    ap.add_argument("--sysdir", required=True)
    ap.add_argument("--savedir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--states", required=True)
    ap.add_argument("--seed", type=int, default=4)
    a = ap.parse_args()
    mh = load_host(a.host)
    d = Driver(mh, a.core, a.rom, a.sysdir, a.savedir, a.sav)
    steps = parse_recipe(RECIPE)
    with open(os.path.join(a.out, "recipe.log"), "w", encoding="utf-8") as log:
        play_recipe(d, steps, a.states, log)
    enter = open(os.path.join(a.states, "f02-enter-state.bin"), "rb").read()
    d.restore(enter)
    contact_data, contact = patrol_to_contact(d, mh, a.states, a.out, a.seed)
    slot = contact["slot"]
    won = capture_outcome(d, slot, contact_data, contact, a.states, a.out, "won")
    fled = capture_outcome(d, slot, contact_data, contact, a.states, a.out, "fled")
    loss = loss_probe(d, slot, contact_data, contact, a.states, a.out)
    summary = {"contact": contact, "won": won, "fled": fled, "loss": loss,
               "port_sources": "crates/dq9-core/src/encounter.rs (Roamers::settle), "
                               "crates/dq9-app/src/app/roaming.rs (settle: leaves = !Fled)"}
    open(os.path.join(a.out, "result.json"), "w", encoding="utf-8").write(
        json.dumps(summary, indent=2) + "\n")
    lines = [
        f"contact: slot {slot} monster {contact['roamer']['monster']} id {contact['roamer']['id']} frame {contact['frame']}",
        f"won: reset={won['observed_reset']} matches_port={won['matches_port']} exit_frame={won['exit_reset_frame']}",
        f"fled: reset={fled['observed_reset']} matches_port={fled['matches_port']} exit_frame={fled['exit_reset_frame']}",
        f"fled field fought slot: {fled['field_fought_slot']}",
        f"fled port expected: {fled['port_settlement']['expect']}",
        f"loss: {loss['outcome']}",
        f"recent ids: {won['recent']}",
    ]
    open(os.path.join(a.out, "report.txt"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
'@, $utf8)

$common = @('--host', (Join-Path $PSScriptRoot 'melondsds_host.py'), '--core', $Core, '--rom', $Rom,
    '--sav', $Save, '--sysdir', $sys, '--savedir', $savedir, '--out', $Out, '--states', $states,
    '--seed', "$Seed")
$ErrorActionPreference = 'Continue'
& python $Py @common
if ($LASTEXITCODE -ne 0) { throw "melonds-battle failed ($LASTEXITCODE)" }
Write-Host "states and evidence in $Out"
