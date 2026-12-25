type Box = { number }
type Best = { [string]: number }

local START = vector.create(-4672, 80, 5776)
local GATES: { { name: string, box: Box, back: vector } } = {
    { name = "Gantry", box = { -5100, -100, -5100, -3900, 600, -3456 }, back = vector.create(-4672, 80, -3900) },
    { name = "Pits", box = { 2400, -100, -5000, 4400, 600, -3600 }, back = vector.create(2700, 80, -4300) },
    { name = "Stacks", box = { 3800, 1500, 2700, 5400, 2200, 5000 }, back = vector.create(4500, 1616, 3300) },
    { name = "Belts", box = { -1900, 1500, -1900, 1900, 2400, 1900 }, back = vector.create(0, 1616, 1776) },
    { name = "Rings", box = { -1230, 2200, -1230, 1230, 2900, 1230 }, back = vector.create(0, 1616, 1776) },
    { name = "Drop", box = { -1200, 0, -960, 960, 200, 960 }, back = vector.create(0, 1616, 1776) },
}
local SHORTCUTS: { { name: string, box: Box } } = {
    { name = "Behind the pump house", box = { -5400, 100, -2300, -5100, 400, -1500 } },
    { name = "Over the pump house", box = { -5056, 220, -448, -4096, 500, 0 } },
}
local TARGETS = { { "Rigger", 30 }, { "Fitter", 45 }, { "Apprentice", 70 } }
local WHITE, GREY, AMBER, GREEN, RED = 0xFFFFFFFF, 0xB4B4C0FF, 0xFFB850FF, 0x7CFF6BFF, 0xFF7060FF
local LAST = #GATES

local here = false
local back: any = nil
local place = 0
local state = "off"
local started, clock, reached = 0, 0, 0
local splits: { [number]: number } = {}
local legs: Best = store.get("legs") :: any or {}
local best: Best = store.get("best") :: any or {}
local found: { [string]: boolean } = store.get("found") :: any or {}
local old: Best = best
local record = false

local function inside(p: vector, b: Box): boolean
    return p.x > b[1] and p.x < b[4] and p.y - 80 > b[2] and p.y - 80 < b[5] and p.z > b[3] and p.z < b[6]
end

local function save(key: string, value: any)
    local kept, reason = store.set(key, value)
    if not kept then
        log.warn("Not saved:", key, reason)
    end
end

local function clip(t: number): string
    local cents = math.floor(t * 100 + 0.5)
    return string.format("%d:%02d.%02d", cents // 6000, cents // 100 % 60, cents % 100)
end

local function possible(): number?
    local least: { [number]: number } = { [0] = 0 }
    for to = 1, LAST do
        for from = 0, to - 1 do
            local leg = legs[from .. ">" .. to]
            if leg and least[from] and least[from] + leg < (least[to] or math.huge) then
                least[to] = least[from] + leg
            end
        end
    end
    return least[LAST]
end

local function count(): number
    local n = 0
    for _, s in SHORTCUTS do
        n += if found[s.name] then 1 else 0
    end
    return n
end

local function move(to: number)
    place = to
    save("place", to)
    if back and back.alive then
        back:set_pos(if to > 0 then GATES[to].back else START)
    end
end

local function pass(gate: number)
    local leg = reached .. ">" .. gate
    local took = clock - (splits[reached] or 0)
    if took < (legs[leg] or math.huge) then
        legs[leg] = took
        save("legs", legs)
    end
    reached, splits[gate] = gate, clock
    log.info(GATES[gate].name, clip(clock))
    world.trigger(if gate == LAST then "43" else "41")
    if gate == LAST then
        state = "done"
        record = not best[tostring(LAST)] or clock < best[tostring(LAST)]
        if record then
            best = {}
            for i, t in splits do
                best[tostring(i)] = t
            end
            save("best", best)
        end
    end
end

on("map_start", function()
    local info = world.map_info()
    here = info.mod == "outskirts"
    if not here then
        return
    end
    state, place, back = "off", 0, nil
    for _, zone in world.find("xActZone") do
        if math.abs(zone.pos.z - START.z) > 4 or math.abs(zone.pos.x - START.x) > 4 then
            back = zone
        end
    end
    local kept = (store.get("best") or {}) :: Best
    if (kept[tostring(LAST)] or math.huge) < (best[tostring(LAST)] or math.huge) then
        best = kept
    end
    for leg, t in (store.get("legs") or {}) :: Best do
        legs[leg] = math.min(t, legs[leg] or math.huge)
    end
    for name in (store.get("found") or {}) :: any do
        found[name] = true
    end
    save("best", best)
    save("legs", legs)
    save("found", found)
end)

on("load", function()
    if here then
        move((store.get("place") or 0) :: number)
    end
end)

on("tick", function()
    local me = here and player.get()
    local p = me and me.pos
    if not p then
        return
    end
    if p.z > 5440 and p.y < 600 then
        if state ~= "ready" then
            state, reached, splits, old, record = "ready", 0, {}, best, false
            move(0)
        end
        clock = 0
    elseif state == "ready" then
        state, started = "run", game.time()
    end
    if state == "run" then
        clock = game.time() - started
    end
    for i = LAST, 1, -1 do
        if inside(p, GATES[i].box) then
            if i > place then
                move(i)
            end
            if state == "run" and i > reached then
                pass(i)
            end
            break
        end
    end
    for _, s in SHORTCUTS do
        if not found[s.name] and inside(p, s.box) then
            found[s.name] = true
            save("found", found)
            world.trigger("42")
            ui.message(string.format("Shortcut found: %s (%d of %d)", s.name, count(), #SHORTCUTS))
        end
    end
end)

local function right(x: number, y: number, s: string, color: number, size: number?)
    ui.text(x, y, s, { size = size or 0.022, color = color, align = "right" })
end

on("ui_draw", function()
    if not here then
        return
    end
    local y = 0.075
    ui.rect(0.775, 0.012, 0.215, 0.33, 0x00000080)
    right(0.98, 0.02, if state == "off" then "-:--.--" else clip(clock), if state == "done" then AMBER else WHITE, 0.045)
    for i, gate in GATES do
        local mine, theirs = splits[i], old[tostring(i)]
        ui.text(0.785, y, gate.name, { size = 0.022, color = if i == reached + 1 and state == "run" then WHITE else GREY })
        if mine and theirs then
            right(0.98, y, string.format("%+.2f", mine - theirs), if mine < theirs then GREEN else RED)
        elseif mine then
            right(0.98, y, clip(mine), WHITE)
        elseif theirs then
            right(0.98, y, clip(theirs), GREY)
        end
        y += 0.027
    end
    local top, sum = best[tostring(LAST)], possible()
    for _, row in { { "Best", top and clip(top) or "none" }, { "Best possible", sum and clip(sum) or "none" }, { "Shortcuts", count() .. " of " .. #SHORTCUTS } } do
        y += 0.005
        ui.text(0.785, y, row[1], { size = 0.022, color = GREY })
        right(0.98, y, row[2], AMBER)
        y += 0.022
    end
    if state == "ready" then
        for _, target in TARGETS do
            y += 0.027
            ui.text(0.785, y, target[1] :: string, { size = 0.022, color = GREY })
            right(0.98, y, clip(target[2] :: number), if top and top <= target[2] then GREEN else WHITE)
        end
    end
end)
