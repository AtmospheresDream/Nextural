local seconds = 5
local size = 0.075
local title = ""
local start = 0

on("map_start", function()
    local map = world.map_info()
    title = map.local_name or map.name
    start = game.time()
end)

on("ui_draw", function()
    local elapsed = game.time() - start
    if elapsed >= seconds then
        return
    end
    local fade = math.min(elapsed, 1, seconds - elapsed)
    local white = 0xFFFFFF00 + math.round(255 * fade)
    ui.text(0.5, 0.845, title, { size = size, color = white, align = "center" })
end)
