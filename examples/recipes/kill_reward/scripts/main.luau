local reward = 10
local limit = 200

on("death", function(thing, killer)
    if not string.match(thing.kind, "^beast_") then return end
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    if killer ~= visitor then return end
    if visitor.hp < limit then
        visitor:set_hp(math.min(limit, visitor.hp + reward))
    end
end)
