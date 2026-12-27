local size = 0.025
local held = {}

on("map_start", function()
    table.clear(held)
end)

on("input", function(action, down)
    held[action] = down
end)

on("ui_draw", function()
    local actions = {}
    for action, down in held do
        if down then
            table.insert(actions, action)
        end
    end
    table.sort(actions)
    ui.text(0.04, 0.79, table.concat(actions, "  "), { size = size })
end)
