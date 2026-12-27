on("map_start", function(map)
    if map == "next_map__kiln" then
        world.set_next_map("ending")
    end
end)

on("zone_enter", function(zone, visitor)
    if zone.kind == "xTrigMulti" and visitor.kind == "player" then
        world.set_next_map("cave")
        ui.message("The exit leads to the cave.")
    end
end)
