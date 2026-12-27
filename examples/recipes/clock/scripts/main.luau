local size = 0.04

on("ui_draw", function()
    local elapsed = math.floor(game.time())
    local minutes = math.floor(elapsed / 60)
    local seconds = elapsed % 60
    local time = string.format("%d:%02d", minutes, seconds)
    ui.text(0.5, 0.04, time, { size = size, align = "center" })
end)
