local warning = 50
local edge = 0.02
local red = 0xED231BCC

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive or visitor.hp >= warning then
        return
    end
    ui.rect(0, 0, 1, edge, red)
    ui.rect(0, 1 - edge, 1, edge, red)
    ui.rect(0, edge, edge, 1 - 2 * edge, red)
    ui.rect(1 - edge, edge, edge, 1 - 2 * edge, red)
end)
