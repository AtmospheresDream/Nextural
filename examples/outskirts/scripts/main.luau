type Box = { number }
type Best = { [string]: number }

local START = vector.create(-4672, 80, 5776)
local GATES: { { name: string, box: Box, back: vector } } = {
    { name = "Gantry", box = { -5200, -100, -5200, -3900, 600, -3456 }, back = vector.create(-4672, 80, -3900) },
    { name = "Pits", box = { 2400, -100, -5800, 4400, 600, -3600 }, back = vector.create(2700, 80, -4300) },
    { name = "Stacks", box = { 3800, 1500, 2700, 5400, 2200, 5000 }, back = vector.create(4500, 1616, 3300) },
    { name = "Belts", box = { -2200, 1500, -2200, 2200, 2250, 2200 }, back = vector.create(0, 1616, 1900) },
    { name = "Rings", box = { -1230, 2250, -1230, 1230, 2900, 1480 }, back = vector.create(0, 1616, 1900) },
    { name = "Drop", box = { -1200, 0, -960, 960, 200, 960 }, back = vector.create(0, 1616, 1900) },
}
local SHORTCUTS: { { name: string, boxes: { Box } } } = {
    { name = "Long pipe", boxes = { { -5352, 100, -1400, -5200, 420, -400 } } },
    { name = "Pump house roof", boxes = { { -5056, 195, -448, -4096, 500, 600 } } },
    { name = "Slag belt", boxes = { { 0, 60, -5760, 1500, 400, -5480 } } },
    { name = "Old bridge", boxes = { { 450, 1355, -2280, 860, 1500, -2040 } } },
    { name = "Steam", boxes = { { 2700, 1200, -3520, 3120, 2400, -3100 } } },
    { name = "Rock shelf", boxes = { { 5300, 1400, -2800, 6100, 1700, -1400 } } },
    { name = "Crane", boxes = { { 3130, 1750, 560, 3300, 2000, 730 } } },
    { name = "Lower belt", boxes = { { 300, 1200, 4540, 1500, 1500, 4810 } } },
    {
        name = "Straight up",
        boxes = {
            { 300, 2010, 1000, 1480, 2250, 1480 },
            { 1000, 2010, -1480, 1480, 2250, 1000 },
            { -1480, 2010, -1480, 1000, 2250, -1000 },
            { -1480, 2010, -1000, -1000, 2250, -200 },
        },
    },
    { name = "Chimney", boxes = { { -1176, 300, -128, -1008, 1800, 128 } } },
}
local TARGETS = { { "Rigger", 35 }, { "Fitter", 50 }, { "Trainee", 75 } }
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
local note: { string } = {}
local noted = -100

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

local function say(first: string, second: string)
    note, noted = { first, second }, game.time()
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
        local name = "Finished"
        for i = #TARGETS, 1, -1 do
            name = if clock <= TARGETS[i][2] then TARGETS[i][1] :: string else name
        end
        say(name .. ": " .. clip(clock), if record then "New best. The pad starts a new run." else "The pad starts a new run.")
    end
end

on("map_start", function()
    local info = world.map_info()
    here = info.mod == "outskirts"
    if not here then
        return
    end
    state, place, back, noted = "off", 0, nil, -100
    for _, zone in world.find("xActZone") do
        if math.abs(zone.pos.z - START.z) > 4 then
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
            if state == "run" and i > reached and (i < LAST or reached > 0) then
                pass(i)
            end
            break
        end
    end
    for _, s in SHORTCUTS do
        for _, box in s.boxes do
            if not found[s.name] and inside(p, box) then
                found[s.name] = true
                save("found", found)
                world.trigger("42")
                say("Shortcut found: " .. s.name, string.format("%d of %d", count(), #SHORTCUTS))
            end
        end
    end
end)

local function line(y: number, name: string, value: string?, color: number, dim: boolean?)
    ui.text(0.826, y, name, { size = 0.017, color = if dim then GREY else WHITE })
    if value then
        ui.text(0.985, y, value, { size = 0.017, color = color, align = "right" })
    end
end

on("ui_draw", function()
    if not here then
        return
    end
    local rows = if state == "ready" then 13 else 9
    ui.rect(0.818, 0.012, 0.174, 0.05 + rows * 0.021, 0x00000080)
    ui.text(0.985, 0.018, if state == "off" then "-:--.--" else clip(clock), { size = 0.034, color = if record then GREEN elseif state == "done" then AMBER else WHITE, align = "right" })
    local y = 0.058
    for i, gate in GATES do
        local mine, theirs = splits[i], old[tostring(i)]
        local ahead = mine and theirs and mine < theirs + 0.005
        local value = if mine and theirs then string.format("%+.2f", mine - theirs) elseif mine then clip(mine) elseif theirs then clip(theirs) else nil
        line(y, gate.name, value, if ahead then GREEN elseif mine and theirs then RED elseif mine then WHITE else GREY, i ~= reached + 1 or state ~= "run")
        y += 0.021
    end
    local top, sum = best[tostring(LAST)], possible()
    line(y + 0.006, "Best", top and clip(top) or "none", AMBER, true)
    line(y + 0.027, "Possible", sum and clip(sum) or "none", AMBER, true)
    line(y + 0.048, "Shortcuts", count() .. " of " .. #SHORTCUTS, AMBER, true)
    if state == "ready" then
        for i, target in TARGETS do
            line(y + 0.060 + i * 0.021, target[1] :: string, clip(target[2] :: number), if top and top <= target[2] then GREEN else WHITE, true)
        end
    end
    if game.time() - noted < 4 then
        ui.text(0.5, 0.2, note[1], { size = 0.034, color = AMBER, align = "center" })
        ui.text(0.5, 0.245, note[2], { size = 0.022, color = WHITE, align = "center" })
    elseif state == "ready" and not top then
        ui.text(0.5, 0.2, "The clock starts at the yellow line", { size = 0.022, color = WHITE, align = "center" })
    end
end)
