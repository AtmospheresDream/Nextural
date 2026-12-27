local player = require("zt/player")

local gifts = { GIFTS }
local wait = 30
local at = #gifts

on("map_start", function()
    at = -wait
end)

on("load", function()
    at = #gifts
end)

on("tick", function()
    at += 1
    local gift = gifts[at]
    if gift then
        player.give(gift)
    end
end)
