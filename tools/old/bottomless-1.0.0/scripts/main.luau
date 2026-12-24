on("map_start", function(map)
    local number = string.match(map, "_(%d+)$")
    if number then
        ui.message("Floor " .. number)
    end
end)
