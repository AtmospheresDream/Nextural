local limit = 100
local gain = 5
local nextHeal = 0

on("map_start", function()
    nextHeal = game.time() + 1
end)

on("tick", function()
    if game.time() < nextHeal then
        return
    end
    nextHeal += 1
    local visitor = player.get()
    if visitor and visitor.alive and visitor.hp < limit then
        visitor:set_hp(math.min(limit, visitor.hp + gain))
    end
end)
