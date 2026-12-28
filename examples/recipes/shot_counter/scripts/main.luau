local shots, rounds = 0, 0

on("map_start", function()
    shots, rounds = 0, 0
end)

on("shot", function(_, info)
    shots += 1
    rounds += info.count
end)

on("ui_draw", function()
    ui.text(0.02, 0.12, string.format("Shots %d   Projectiles %d", shots, rounds))
end)
