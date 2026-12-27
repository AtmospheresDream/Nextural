local left = 0.04
local best = nil
local racing = false

on("map_start", function(map)
    best = store.get(map)
    racing = true
end)

on("load", function()
    racing = false
end)

on("ui_draw", function()
    local clock = string.format("%.2f", game.time())
    local record = if best then string.format("%.2f", best) else "none"
    local label = if racing then "Time: " else "Practice: "
    ui.text(left, 0.59, label .. clock .. "   Best: " .. record)
end)

on("map_end", function(map, reason)
    if racing and reason == "exit" then
        local time = game.time()
        if not best or time < best then
            assert(store.set(map, time))
        end
    end
end)
