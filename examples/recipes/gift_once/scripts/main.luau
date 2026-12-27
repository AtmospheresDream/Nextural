local gift = "gun_shotgun"
local waiting = false

on("map_start", function()
    waiting = true
end)

on("load", function()
    waiting = false
end)

on("tick", function()
    if not waiting then return end
    local visitor = player.get()
    if visitor and visitor.alive then
        waiting = false
        player.give(gift)
    end
end)
