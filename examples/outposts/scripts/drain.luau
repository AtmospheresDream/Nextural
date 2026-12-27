local on = require("level")("drain")

local SPEED = 1560
local LEGS = {
    { axis = "z", from = -64, to = 3900, start = 0.5, core = vector.create(1792, -228, -104), low = vector.create(1400, -900, -64), high = vector.create(2184, 0, 3968) },
    { axis = "x", from = 1472, to = 5640, start = 2.834, core = vector.create(1432, -228, 3584), low = vector.create(2184, -900, 3190), high = vector.create(4928, 0, 3978) },
    { axis = "z", from = 3264, to = 7296, start = 5.302, core = vector.create(5312, -228, 3224), low = vector.create(4928, -900, 3190), high = vector.create(5704, 400, 7296) },
}
local LENGTH = 2400
local LEAST = 10
local LOSS = { visitor = 0, pushover = 30 }
local UNDER = 1300

local PATIENCE = 170
local GATE_TAG = 42

local since: number? = nil
local lockedSince: number? = nil
local said = {}

local function inside(p, low, high)
    return p.x >= low.x and p.x <= high.x and p.y >= low.y and p.y <= high.y and p.z >= low.z and p.z <= high.z
end

local function say(key, text)
    if not said[key] then
        said[key] = true
        ui.message(text)
    end
end

local function reset()
    since = nil
    lockedSince = nil
    said = {}
end

on("map_start", reset)
on("load", function()
    reset()
    for _, e in world.find("*") do
        for _, leg in LEGS do
            local p = e.pos
            local across = leg.axis == "z" and "x" or "z"
            local way = p and p[leg.axis] - leg.core[leg.axis]
            if way and way > 8 and way < 5000 and math.abs(p[across] - leg.core[across]) < 1 and p.y > leg.core.y - 1 and p.y < 600 and p.y ~= 0 then
                local began = game.time() - leg.start - way / SPEED
                if not since or began < since then
                    since = began
                end
            end
        end
    end
end)

local function gap(p): (number?, number?)
    if not since then
        return nil
    end
    local t = game.time() - since
    for n, leg in LEGS do
        if inside(p, leg.low, leg.high) then
            local front = math.max(leg.from + SPEED * (t - leg.start), leg.from - 1200)
            return p[leg.axis] - front, n
        end
    end
    return nil
end

on("tick", function()
    local me = player.get()
    if not me or not me.alive then
        return
    end
    local p = me.pos
    if not since then
        if p.z > 256 and p.z < 600 and p.x > 1536 and p.x < 2048 and p.y < -400 then
            since = game.time()
            say("run", "The dam is going. RUN!")
        elseif p.y < -500 and p.x < 2560 and p.z < -128 then
            say("lock", "Something big is behind that gate.")
            lockedSince = lockedSince or game.time()
            if game.time() - lockedSince > PATIENCE and not said.gate then
                say("gate", "The water behind the wall breaks the last gate open.")
                world.trigger(GATE_TAG)
            end
        end
        return
    end
    local behind, leg = gap(p)
    if not behind or behind > -40 or behind < -LENGTH or said["hit" .. leg] then
        return
    end
    said["hit" .. leg] = true
    local loss = LOSS[game.skill()] or 60
    local hp = me.hp or 0
    if loss > 0 and hp > LEAST then
        me:set_hp(math.max(LEAST, hp - loss))
    end
    ui.message("The water throws you against the wall.")
end)

on("ui_draw", function()
    local me = since and player.get()
    local behind = me and me.alive and gap(me.pos)
    if not behind then
        return
    end
    if behind < -40 then
        local under = 1 + (behind + 40) / UNDER
        if under > 0 then
            ui.rect(0, 0, 1, 1, 0x6E9A9C00 + math.floor(math.min(1, under * 1.4) * 235))
        end
        return
    end
    local text = string.format("FLOOD %d M BEHIND", math.max(1, behind // 40))
    ui.text(0.5, 0.14, text, { size = 0.04, align = "center", color = if behind < 500 then 0xFF5030FF else 0xF0D8A0FF })
end)
