local sync = require("zt/sync")
local door = "7"
local plates = 0
local opened = false

on("map_start", function()
    plates = 0
    opened = false
    if net.is_host() then sync.var("open", false) end
end)

on("map_end", function()
    if net.is_host() then sync.var("open", false) end
end)

on("tick", function()
    if net.state() ~= "joined" then
        local left = 0
        local right = 0
        for _, visitor in world.find("player") do
            local position = visitor.pos
            if position.y <= 128 and math.abs(position.z) <= 128 then
                if position.x >= -640 and position.x <= -384 then left = 1 end
                if position.x >= 384 and position.x <= 640 then right = 1 end
            end
        end
        plates = left + right
        if net.is_host() then
            sync.var("plates", plates)
            sync.var("open", opened or plates == 2)
        end
    end
    if not opened and sync.var("open", nil) then opened = world.trigger(door) end
end)

on("ui_draw", function()
    local count = sync.var("plates", nil) or plates
    ui.text(0.04, 0.73, "Plates: " .. count .. "/2")
end)
