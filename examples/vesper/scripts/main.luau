type Bell = { name: string, pos: vector, trigger: any, rung: boolean }

local BELLS: { { name: string, pos: vector } } = {
    { name = "The chapel bell", pos = vector.create(2280, 1834, -1850) },
    { name = "The rim bell", pos = vector.create(-4640, 1600, -1180) },
    { name = "The bell in the ice", pos = vector.create(-30, 540, -5760) },
}
local GREAT = vector.create(0, 2790, 0)
local HILL = vector.create(2280, 0, -2700)
local INN = vector.create(-665, 104, 3610)
local WHITE, GREY, AMBER, GREEN = 0xFFFFFFFF, 0xB4BCD2FF, 0xFFC860FF, 0x9CF0B0FF

local here = false
local bells: { Bell } = {}
local great: Bell? = nil
local inn: Bell? = nil
local started: number? = nil
local timed = false
local finished: number? = nil
local record = false
local best: number? = store.get("best") :: any
local rounds: { [string]: boolean } = store.get("rounds") :: any or {}
local note: { string } = {}
local noted, asked, tried = -100, -100, -100
local ways = {
    rim = { sum = 0, last = nil :: number?, title = "Once round the rim", text = "Nobody marked that way." },
    roofs = { sum = 0, last = nil :: number?, title = "Once round over the roofs", text = "Not one foot on the ground." },
}

local function clip(t: number): string
    local cents = math.floor(t * 100 + 0.5)
    return string.format("%d:%02d.%02d", cents // 6000, cents // 100 % 60, cents % 100)
end

local function say(first: string, second: string)
    note, noted = { first, second }, game.time()
end

local function save(key: string, value: any)
    local kept, reason = store.set(key, value)
    if not kept then
        log.warn("Not saved:", key, reason)
    end
end

local function near(a: vector, b: vector): boolean
    return vector.magnitude(a - b) < 260
end

local function silent(): number
    local n = 0
    for _, bell in bells do
        n += if bell.rung then 0 else 1
    end
    return n
end

on("map_start", function()
    here = world.map_info().mod == "vesper"
    if not here then
        return
    end
    local triggers = world.find("xTrig")
    local function pick(name: string, pos: vector): Bell
        for _, trigger in triggers do
            if near(trigger.pos, pos) then
                return { name = name, pos = pos, trigger = trigger, rung = false }
            end
        end
        return { name = name, pos = pos, trigger = nil, rung = true }
    end
    bells = {}
    for i, bell in BELLS do
        bells[i] = pick(bell.name, bell.pos)
    end
    great = pick("The great bell", GREAT)
    inn = pick("The inn", INN)
    started, finished, record, timed, noted, asked, tried = nil, nil, false, true, -100, -100, -100
    for _, way in ways do
        way.sum, way.last = 0, nil
    end
end)

on("load", function()
    started, timed = nil, false
end)

local function round(key: string, p: vector, on_way: boolean)
    local way = ways[key]
    if rounds[key] or not on_way then
        way.sum, way.last = 0, nil
        return
    end
    local angle = math.atan2(p.x, -p.z)
    if way.last then
        local step = (angle - way.last + math.pi) % (2 * math.pi) - math.pi
        way.sum += step
    end
    way.last = angle
    if math.abs(way.sum) > 2 * math.pi - 0.15 then
        rounds[key] = true
        save("rounds", rounds)
        world.trigger("40")
        say(way.title, way.text)
    end
end

on("tick", function()
    local me = here and player.get()
    local p = me and me.pos
    if not p then
        return
    end
    local now = game.time()
    if timed and not started and not finished and p.z < 5000 then
        started = now
        if silent() == 3 then
            say("Three bells are silent", "Ring them, and the great bell wakes.")
        end
    end
    for _, bell in bells do
        if not bell.rung and not bell.trigger.alive then
            bell.rung = true
            local left = silent()
            say(bell.name, if left == 0 then "The great bell is awake." else "A good moment to save.")
        end
    end
    local last = great :: Bell
    if last and not last.rung then
        if not last.trigger.alive then
            last.rung = true
            finished = if started then now - (started :: number) else 0
            if started and (not best or (finished :: number) < (best :: number)) then
                record = best ~= nil
                best = finished
                save("best", best)
            end
        elseif silent() > 0 and p.y > 2540 and p.y < 2900 and p.x * p.x + p.z * p.z < 330 * 330 and now - asked > 8 then
            asked = now
            say("It will not move", "Three small bells have to call it first.")
        end
    end
    local bar = inn :: Bell
    if bar and not bar.rung then
        if not bar.trigger.alive then
            bar.rung = true
        elseif now - tried > 8 and p.x > -550 and p.x < -420 and math.abs(p.z - 3610) < 90 and p.y < 200 then
            tried = now
            say("Barred from inside", "No smoke from the chimney.")
        end
    end
    local feet = p.y - 80
    local out = math.sqrt(p.x * p.x + p.z * p.z)
    round("rim", p, feet > 1000 and out > 4600)
    local ground = if (p.x - HILL.x) ^ 2 + (p.z - HILL.z) ^ 2 < 1560 ^ 2 then 640 else 210
    round("roofs", p, feet > ground and out > 1300 and out < 4900)
end)

on("ui_draw", function()
    if not here then
        return
    end
    local now = game.time()
    if started then
        ui.text(0.985, 0.018, clip(finished or now - started), { size = 0.03, color = if finished then AMBER else WHITE, align = "right" })
        if best then
            ui.text(0.985, 0.052, "Best " .. clip(best :: number), { size = 0.018, color = GREY, align = "right" })
        end
    end
    if finished then
        ui.text(0.5, 0.16, "Vesper", { size = 0.06, color = AMBER, align = "center" })
        if started then
            ui.text(0.5, 0.235, clip(finished :: number) .. (if record then "  New best" else ""), { size = 0.034, color = if record then GREEN else WHITE, align = "center" })
        end
        for i, key in { "rim", "roofs" } do
            local done = rounds[key]
            ui.text(0.5, 0.265 + 0.03 * i, ways[key].title .. (if done then ": done" else ": not yet"), { size = 0.022, color = if done then GREEN else GREY, align = "center" })
        end
    elseif now - noted < 4.5 then
        ui.text(0.5, 0.2, note[1], { size = 0.036, color = AMBER, align = "center" })
        ui.text(0.5, 0.25, note[2], { size = 0.022, color = WHITE, align = "center" })
    end
end)
