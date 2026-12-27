local left = 0.04
local deaths = 0

on("map_start", function()
    deaths = store.get("deaths") or 0
end)

on("map_end", function(map, reason)
    if reason == "death" then
        assert(store.set("deaths", deaths + 1))
    end
end)

on("ui_draw", function()
    ui.text(left, 0.655, "Deaths: " .. deaths)
end)
