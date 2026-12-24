local on = require("level")("drain")

local SPEED = 1100
local LEGS = {
    { axis = "z", from = -64, to = 3900, start = 1.6, low = vector.create(1400, -900, -64), high = vector.create(2184, 0, 3968) },
    { axis = "x", from = 1472, to = 5640, start = 4.91, low = vector.create(2184, -900, 3190), high = vector.create(4928, 0, 3978) },
    { axis = "z", from = 3264, to = 7296, start = 8.41, low = vector.create(4928, -900, 3190), high = vector.create(5704, 400, 7296) },
}
local BREATH = 1.5

local PATIENCE = 170
local GATE_TAG = 42

local since: number? = nil
local lockedSince: number? = nil
local wetSince: number? = nil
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
    wetSince = nil
    said = {}
end

on("map_start", reset)
on("load", reset)

local function gap(p): number?
    if not since then
        return nil
    end
    local t = game.time() - since
    for _, leg in LEGS do
        if inside(p, leg.low, leg.high) then
            local front = math.clamp(leg.from + SPEED * (t - leg.start), leg.from - 1200, leg.to)
            return p[leg.axis] - front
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
    local behind = gap(p)
    if not behind or behind > -40 then
        wetSince = nil
        return
    end
    local now = game.time()
    wetSince = wetSince or now
    say("wet", "The flood has you. Get ahead of it!")
    if now - wetSince > BREATH then
        wetSince = now + 4
        if game.skill() ~= "visitor" and (me.hp or 0) > 10 then
            me:set_hp(10)
            ui.message("It throws you against the wall.")
        end
    end
end)

on("ui_draw", function()
    local me = since and player.get()
    local behind = me and me.alive and gap(me.pos)
    if not behind then
        return
    end
    local text = if behind < -40 then "GET AHEAD OF THE WATER" else string.format("FLOOD %d M BEHIND", math.max(1, behind // 40))
    ui.text(0.5, 0.14, text, { size = 0.04, align = "center", color = if behind < 500 then 0xFF5030FF else 0xF0D8A0FF })
end)
