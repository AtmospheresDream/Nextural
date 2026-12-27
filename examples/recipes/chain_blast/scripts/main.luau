local radius = 300
local damage = 60

on("death", function(brute, killer)
    if brute.kind ~= "beast_brute" then return end
    local centre = brute.pos
    local visitor = player.get()
    if visitor and visitor.alive and vector.magnitude(visitor.pos - centre) <= radius then
        visitor:hurt(damage, killer)
    end
    for _, thing in world.find("*") do
        if thing == visitor or not thing.alive or not thing.hp then continue end
        if vector.magnitude(thing.pos - centre) <= radius then
            thing:hurt(damage, killer)
        end
    end
end)
