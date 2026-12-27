local seconds = 60
local warning = 10
local finish = nil

on("map_start", function(map)
    finish = nil
    if map == "practice__yard" then
        finish = game.time() + seconds
    end
end)

on("tick", function()
    if finish and game.time() >= finish then
        finish = nil
        for _, x in { -768, 0, 768 } do
            world.spawn("beast_brute", vector.create(x, 80, -960))
        end
    end
end)

on("ui_draw", function()
    if finish then
        local left = math.ceil(finish - game.time())
        local colour = if left <= warning then 0xFF3535FF else 0xFFFFFFFF
        ui.text(0.96, 0.68, tostring(left), { align = "right", size = 0.06, color = colour })
    end
end)
