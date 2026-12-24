local on = require("level")("ward")

local BEDSIDE = vector.create(0, 100, -4835)
local SHUTTER = vector.create(0, 100, -4264)
local KEY = vector.create(8192, 84, -4796)
local SHUTTER_DOWN = vector.create(0, 128, -4448)
local BLACK = 0x000000FF
local PAPER = 0xE8E4D000

local shutter: Entity? = nil
local dark_until = 0
local first = ""
local second = ""
local line_from = 0
local line_until = 0

local function say(top, bottom, seconds)
    first = top
    second = bottom
    line_from = game.time()
    line_until = line_from + seconds
end

local function near(a, b)
    return a ~= nil and vector.magnitude(a - b) < 60
end

local function find_shutter()
    shutter = nil
    for _, ent in world.find("xPathDest") do
        if near(ent.pos, SHUTTER_DOWN) then
            shutter = ent
        end
    end
end

on("map_start", function()
    dark_until = 0
    say("The way out is locked.", "The surgeon has the red key.", 7)
    find_shutter()
end)

on("load", function()
    dark_until = 0
    line_until = 0
    find_shutter()
end)

on("zone_enter", function(zone)
    if near(zone.pos, BEDSIDE) then
        dark_until = game.time() + 0.6
    elseif near(zone.pos, SHUTTER) and shutter and near(shutter.pos, SHUTTER_DOWN) then
        say("No power in Surgery.", "The breaker is in X-ray.", 5)
    end
end)

on("pickup", function(_, item)
    if near(item.pos, KEY) then
        dark_until = game.time() + 0.5
    end
end)

on("ui_draw", function()
    local now = game.time()
    if now < dark_until or (now > dark_until + 0.12 and now < dark_until + 0.22) then
        ui.rect(0, 0, 1, 1, BLACK)
        return
    end
    if now < line_until then
        local seen = math.min(1, (now - line_from) * 2, (line_until - now) * 2)
        local color = PAPER + math.floor(255 * math.max(0, seen))
        ui.text(0.05, 0.18, first, { size = 0.045, color = color })
        ui.text(0.05, 0.245, second, { size = 0.045, color = color })
    end
end)
