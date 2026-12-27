local seconds = 5
local difficulty = ""

on("map_start", function()
    difficulty = game.skill()
end)

on("ui_draw", function()
    if game.time() < seconds then
        ui.text(0.96, 0.23, "Skill: " .. difficulty, { align = "right" })
    end
end)
