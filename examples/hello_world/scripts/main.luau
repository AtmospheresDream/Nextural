print("Hello World loaded")

local shown_until = 0

on("map_start", function()
    shown_until = game.time() + 8
end)

on("ui_draw", function()
    if game.time() < shown_until then
        ui.text(0.5, 0.3, "Hello from Nextural!", { size = 0.05, align = "center" })
    end
end)
