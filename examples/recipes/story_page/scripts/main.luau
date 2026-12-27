local story = assert(assets.read_text("ui/story.txt"))
local start = nil

on("map_start", function()
    local visitor = player.get()
    start = visitor and visitor.pos
end)

on("load", function()
    start = nil
end)

on("tick", function()
    if not start then
        return
    end
    local visitor = player.get()
    if game.time() >= 8 or (visitor and vector.magnitude(visitor.pos - start) > 128) then
        start = nil
    end
end)

on("ui_draw", function()
    if not start then
        return
    end
    ui.rect(0.2, 0.2, 0.6, 0.48, 0x101921EF)
    ui.image("ui/badge.png", 0.44, 0.24, 0.12, 0.2)
    local height = 0.48
    for line in string.gmatch(story, "[^\r\n]+") do
        ui.text(0.5, height, line, { size = 0.035, align = "center" })
        height += 0.07
    end
end)
