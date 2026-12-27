local left = 0.04
local middle = 80

local function line(y, text, number)
    ui.text(left, y, string.format(text, math.round(number)))
end

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then
        return
    end
    line(0.22, "x %d", visitor.pos.x)
    line(0.27, "y %d", visitor.pos.y - middle)
    line(0.32, "z %d", visitor.pos.z)
    line(0.37, "%d degrees", visitor.ori.x)
end)
