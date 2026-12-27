local places = { 0, -768, 768 }
local gift = "armor_high"
local wave = nil
local brutes = {}

on("map_start", function()
    wave = nil
    table.clear(brutes)
end)

on("zone_enter", function(zone, visitor)
    if world.map_name() ~= "practice__yard" or wave ~= nil then return end
    if zone.kind ~= "xTrigMulti" or visitor.kind ~= "player" then return end
    wave = 0
end)

on("tick", function()
    if wave == nil or wave > #places then return end
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    for _, brute in brutes do
        if brute.alive then return end
    end
    wave += 1
    if wave > #places then
        ui.message("Well done!")
        player.give(gift)
        return
    end
    ui.message("Wave " .. wave)
    for index = 1, wave do
        local place = vector.create(places[index], 80, -1664)
        brutes[index] = world.spawn("beast_brute", place)
    end
end)
