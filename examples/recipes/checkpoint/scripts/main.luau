local message = "Checkpoint"
local checkpoint = nil
local returning = false

on("map_start", function(map)
    returning = map == "practice__yard" and checkpoint ~= nil
end)

on("zone_enter", function(zone, visitor)
    if world.map_name() ~= "practice__yard" or checkpoint then return end
    if zone.kind == "xTrigMulti" and visitor.kind == "player" then
        checkpoint = zone.pos
        ui.message(message)
    end
end)

on("map_end", function(map, reason)
    if reason ~= "death" then
        checkpoint = nil
    end
end)

on("tick", function()
    if not returning then return end
    local visitor = player.get()
    if visitor and visitor.alive then
        returning = false
        visitor:set_pos(checkpoint)
    end
end)
