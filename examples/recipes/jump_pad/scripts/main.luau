local speed = 1440

on("zone_enter", function(zone, visitor)
    if world.map_name() ~= "practice__yard" then return end
    if zone.kind ~= "xTrigMulti" or visitor ~= player.get() then return end
    if visitor.alive then
        visitor:push(vector.create(0, speed, 0))
    end
end)
