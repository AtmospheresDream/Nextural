local kills = 0

on("map_start", function() kills = 0 end)

on("death", function(thing)
    if string.match(thing.kind, "^beast_") then kills += 1 end
end)

on("ui_draw", function()
    ui.text(0.04, 0.1, "Kills: " .. kills)
end)
