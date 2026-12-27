type Box = { number }
type Best = { [string]: number }
type Runner = { stage: number, gate: number, clock: number, seen: number }

local START, LINE = vector.create(-4672, 80, 5776), vector.create(-4672, 80, 5300)
local GATES: { { name: string, box: Box, back: vector } } = {
    { name = "Gantry", box = { -5200, -100, -5200, -3900, 600, -3456 }, back = vector.create(-4672, 80, -3900) },
    { name = "Pits", box = { 2400, -100, -5800, 4400, 600, -3600 }, back = vector.create(2700, 80, -4300) },
    { name = "Stacks", box = { 3800, 1500, 2700, 5400, 2200, 5000 }, back = vector.create(4500, 1616, 3300) },
    { name = "Belts", box = { -2200, 1500, -2200, 2200, 2250, 2200 }, back = vector.create(0, 1616, 1900) },
    { name = "Rings", box = { -1230, 2250, -1230, 1230, 2900, 1480 }, back = vector.create(0, 1616, 1900) },
    { name = "Drop", box = { -1700, 0, -1700, 1700, 200, 1700 }, back = vector.create(0, 1616, 1900) },
}
local SHORTCUTS: { { name: string, boxes: { Box }, over: Box?, open: boolean? } } = {
    { name = "Long pipe", boxes = { { -5352, 100, -1400, -5200, 420, -400 } } },
    { name = "Pump house roof", boxes = { { -5056, 195, -448, -4096, 500, 600 } } },
    { name = "Slag belt", boxes = { { 0, 60, -5760, 1500, 400, -5480 } } },
    { name = "Old bridge", boxes = { { 450, 1355, -2280, 860, 1500, -2040 } }, over = { 340, -120, -2300, 800, 200, -2030 } },
    { name = "Steam", boxes = { { 2600, 1200, -3700, 3240, 2400, -3100 } } },
    { name = "Rock shelf", boxes = { { 5300, 1400, -2800, 6100, 1700, -1400 } } },
    { name = "Crane", boxes = { { 3130, 1750, 560, 3300, 2000, 730 } } },
    { name = "Lower belt", boxes = { { 300, 1200, 4540, 1500, 1500, 4810 } } },
    {
        name = "Straight up",
        boxes = {
            { 300, 2010, 1000, 1480, 2200, 1480 },
            { 1000, 2010, -1480, 1480, 2200, 1000 },
            { -1480, 2010, -1480, 1000, 2200, -1000 },
            { -1480, 2010, -1000, -1000, 2200, -200 },
        },
    },
    { name = "Chimney", boxes = { { -1176, 300, -128, -1008, 1800, 128 } } },
    { name = "Tower ledge", boxes = { { -2230, 480, -900, -1900, 800, 1100 } } },
}
local LOOKOUT: Box = { -4960, 1400, 5440, -4360, 1800, 6000 }
local ROUND: { Box } = { { -4000, 1200, -6300, 4000, 3200, -4900 }, { -5900, 1200, -4000, -4500, 3200, 1000 } }
local TARGETS = { { "Acrobat", 25 }, { "Rigger", 35 }, { "Fitter", 50 }, { "Trainee", 75 } }
local READY, RUN, DONE = 1, 2, 3
local PLACES = { "1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th" }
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
local long = (store.get("long") or math.huge) :: number
local all = (store.get("all") or math.huge) :: number
local passed: { [number]: boolean } = {}
local old: Best = best
local record = false
local note: { string } = {}
local noted = -100
local runners: { [number]: Runner } = {}
local told, go, beeped = 0, 0, 0
local race, held, armed = "off", false, true

net.define("runner", { who = "u8", stage = "u8", gate = "u8", clock = "f32" })
net.define("race", { left = "f32" }, { reliable = true })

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

local function together(): boolean
    local how = net.state()
    return how == "hosting" or how == "joined"
end

local function named(who: number): string
    for _, peer in net.peers() do
        if peer.id == who then
            return peer.name
        end
    end
    return "Player"
end

local function stage(): number
    return if state == "ready" then READY elseif state == "run" then RUN elseif state == "done" then DONE else 0
end

local function ending(): string
    return if together() then "Red button: end the level for all" else "Red button: end the level"
end

local function heard(who: number, now: { stage: number, gate: number, clock: number })
    local was = runners[who]
    runners[who] = { stage = now.stage, gate = math.min(now.gate, LAST), clock = now.clock, seen = game.time() }
    if was and was.stage == RUN and now.stage == DONE and state ~= "done" then
        say(named(who) .. ": " .. clip(now.clock), "is at the finish")
    end
end

local function set_race(left: number)
    if left > 0 then
        race, go, noted = "count", game.time() + left, -100
    elseif race == "count" then
        race = "off"
        say("No race", "Somebody left the start too early")
    end
end

net.on("runner", function(from, data)
    if net.is_host() then
        heard(from, data :: any)
    elseif from == 1 and data.who ~= net.self() then
        heard(data.who, data :: any)
    end
end)

net.on("race", function(from, data)
    if from == 1 and not net.is_host() then
        set_race(math.min(data.left, 5))
    end
end)

on("net_leave", function(peer)
    runners[peer] = nil
end)

on("net_session_end", function()
    runners, race, armed = {}, "off", true
end)

local function tell()
    if net.is_host() then
        local all, waiting = 1, state == "ready"
        net.send("all", "runner", { who = 1, stage = stage(), gate = reached, clock = clock })
        for who, runner in runners do
            all += 1
            waiting = waiting and runner.stage == READY and game.time() - runner.seen < 2
            net.send("all", "runner", { who = who, stage = runner.stage, gate = runner.gate, clock = runner.clock })
        end
        waiting = waiting and all > 1 and all == math.max(#net.peers(), 2)
        armed = armed or not waiting
        if waiting and armed and race == "off" then
            armed = false
            set_race(5)
            net.send("all", "race", { left = 5 })
        elseif race == "count" and not waiting then
            set_race(0)
            net.send("all", "race", { left = 0 })
        end
    else
        net.send("host", "runner", { who = net.self() or 0, stage = stage(), gate = reached, clock = clock })
    end
end

local function move(to: number)
    place = to
    save("place", to)
    if back and back.alive then
        back:set_pos(if to > 0 then GATES[to].back elseif race == "on" then LINE else START)
    end
end

local function begin(now: string)
    state, started, reached, splits, passed, old, record = now, game.time(), 0, {}, {}, best, false
    for _, s in SHORTCUTS do
        s.open = false
    end
    move(0)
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
        local whole = true
        for i = 1, LAST do
            whole = whole and splits[i] ~= nil
        end
        local first_whole = whole and clock < all
        if first_whole then
            all = clock
            save("all", all)
        end
        local name = "Finished"
        for i = #TARGETS, 1, -1 do
            name = if clock <= TARGETS[i][2] then TARGETS[i][1] :: string else name
        end
        local first, rank = name .. ": " .. clip(clock), 1
        if race == "on" then
            for _, runner in runners do
                rank += if runner.stage == DONE and runner.clock < clock then 1 else 0
            end
            first = (PLACES[rank] or "") .. ", " .. first
        end
        say(first, if record then "New best" elseif first_whole then "New best through all six" else "")
    end
end

on("map_start", function()
    local info = world.map_info()
    here = info.mod == "outskirts"
    if not here then
        return
    end
    state, place, back, noted = "off", 0, nil, -100
    runners, race, armed, held, told = {}, "off", true, false, 0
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
    long = math.min((store.get("long") or math.huge) :: number, long)
    all = math.min((store.get("all") or math.huge) :: number, all)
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
    local hall = p.z > 5440 and p.y < 600
    held = held and hall
    if together() and game.time() - told > 0.25 then
        told = game.time()
        tell()
    end
    if race == "count" then
        local before = math.ceil(go - game.time() + 1 / 60)
        if game.time() >= go then
            race = "off"
            if hall then
                race, held = "on", true
                begin("run")
            end
            world.trigger("43")
        elseif before < beeped and before < 4 then
            world.trigger("41")
        end
        beeped = before
    end
    if hall and not held then
        if state ~= "ready" then
            if race == "on" then
                race = "off"
                if state == "run" then
                    say("Out of the race", "A new run starts at the yellow line")
                end
            end
            begin("ready")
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
    for i, box in ROUND do
        passed[i] = passed[i] or inside(p, box)
    end
    if state == "run" and inside(p, LOOKOUT) then
        state = "off"
        if passed[1] and passed[2] then
            say("The long way round: " .. clip(clock), if clock < long then "New best" else "Best: " .. clip(long))
            if clock < long then
                long = clock
                save("long", long)
            end
        else
            say("The lookout", "There is a longer way up here")
        end
        world.trigger("42")
    end
    for _, s in SHORTCUTS do
        s.open = s.open or not s.over or inside(p, s.over)
        for _, box in s.boxes do
            if s.open and not found[s.name] and inside(p, box) then
                found[s.name] = true
                save("found", found)
                world.trigger("42")
                log.info("Shortcut", s.name)
                say("Shortcut found: " .. s.name, string.format("%d of %d", count(), #SHORTCUTS))
            end
        end
    end
end)

local function plate(y: number, height: number, wide: number)
    ui.rect(0.5 - wide / 2, y, wide, height, 0x000000A0)
end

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
    local top, sum = best[tostring(LAST)], possible()
    local first = if top and top <= TARGETS[2][2] then 1 else 2
    local others = if together() then net.peers() else {}
    local rows = 9 + (if all < math.huge then 1 else 0) + (if long < math.huge then 1 else 0) + (if state == "ready" then #TARGETS - first + 2 else 0) + (if #others > 1 then #others - 0.5 else 0)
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
    line(y + 0.006, "Best", top and clip(top) or "none", AMBER, true)
    if all < math.huge then
        line(y + 0.027, "All six", clip(all), AMBER, true)
        y += 0.021
    end
    line(y + 0.027, "Possible", sum and clip(sum) or "none", AMBER, true)
    line(y + 0.048, "Shortcuts", count() .. " of " .. #SHORTCUTS, AMBER, true)
    y += 0.069
    if long < math.huge then
        line(y, "Round", clip(long), AMBER, true)
        y += 0.021
    end
    if state == "ready" then
        y += 0.012
        for i = first, #TARGETS do
            line(y, TARGETS[i][1] :: string, clip(TARGETS[i][2] :: number), if top and top <= TARGETS[i][2] then GREEN else WHITE, true)
            y += 0.021
        end
    end
    y += 0.012
    for _, peer in others do
        local runner = runners[peer.id]
        if peer.id ~= net.self() then
            local at = if not runner or game.time() - runner.seen > 5 then "" elseif runner.stage == READY then "Start" elseif runner.stage == DONE then clip(runner.clock) elseif runner.stage == RUN then GATES[math.min(runner.gate + 1, LAST)].name else "Off course"
            line(y, string.sub(peer.name, 1, 12), at, if runner and runner.stage == DONE then GREEN else WHITE, true)
            y += 0.021
        end
    end
    if race == "count" then
        ui.text(0.5, 0.3, tostring(math.max(1, math.ceil(go - game.time()))), { size = 0.12, color = AMBER, align = "center" })
        ui.text(0.5, 0.43, "Race. Wait behind the line", { size = 0.022, color = WHITE, align = "center" })
    elseif race == "on" and clock < 1 then
        ui.text(0.5, 0.3, "Go", { size = 0.12, color = GREEN, align = "center" })
    end
    if state == "done" then
        plate(0.892, 0.064, 0.6)
        ui.text(0.5, 0.9, "Blue pad: new run     " .. ending(), { size = 0.02, color = WHITE, align = "center" })
        ui.text(0.5, 0.928, "On the last screen, Escape leads to the menu", { size = 0.02, color = GREY, align = "center" })
    end
    if game.time() - noted < (if state == "done" then 6 else 4) then
        plate(0.188, 0.09, 0.5)
        ui.text(0.5, 0.2, note[1], { size = 0.034, color = AMBER, align = "center" })
        ui.text(0.5, 0.245, note[2], { size = 0.022, color = WHITE, align = "center" })
    elseif state == "ready" and race == "off" and (#others > 1 or not top) then
        plate(0.622, if #others > 1 then 0.07 else 0.04, 0.42)
        ui.text(0.5, 0.63, "The clock starts at the yellow line", { size = 0.022, color = WHITE, align = "center" })
        if #others > 1 then
            ui.text(0.5, 0.66, "When all stand here, a race starts", { size = 0.022, color = WHITE, align = "center" })
        end
    end
end)
