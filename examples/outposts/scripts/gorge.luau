local on = require("level")("gorge")

local shown = false

on("map_start", function()
    shown = false
end)

on("zone_enter", function(zone, ent)
    local me = player.get()
    if shown or not me or ent.id ~= me.id then
        return
    end
    if zone.pos.y > -700 and zone.pos.x > 1200 and zone.pos.x < 2500 and zone.pos.z > -1100 then
        shown = true
    elseif zone.pos.z < -4500 and zone.pos.z > -4900 then
        shown = true
        ui.message("The sluice is shut. Its valve is in the room up there, behind the falls.")
    end
end)
