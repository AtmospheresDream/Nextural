local PLACES = {
    "Pump Works",
    "Foundry",
    "Cold Laboratory",
    "Red Ward",
    "Dry Canyon",
    "Night Shift",
    "Old Crypt",
    "Sunken Baths",
    "Overgrown Yards",
    "Scrap Heaps",
    "Cell Block",
    "Moon Gorge",
}

on("map_start", function(map)
    local number = string.match(map, "_(%d+)$")
    if not number then
        return
    end
    local hum = world.find("xAmbient")[1]
    local place = hum and PLACES[math.round(hum.pos.x) % 32]
    ui.message("Floor " .. number .. (place and ", " .. place or ""))
end)
