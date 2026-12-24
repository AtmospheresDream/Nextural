local on = require("level")("warehouse")

local at_lever = false

on("map_start", function()
    at_lever = false
end)

on("zone_enter", function(zone, ent)
    if zone.kind ~= "xTrig" or ent.kind ~= "xFpsMove" then
        return
    end
    if zone.pos.z > -2000 then
        at_lever = true
        ui.message("This lever opens the dock shutter.")
    elseif not at_lever then
        ui.message("The dock shutter is down. Find the lever.")
    end
end)
