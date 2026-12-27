local world = require("zt/world")
local game = require("zt/game")
local assets = require("zt/assets")
local ui = require("zt/ui")

local lines: { string } = {}
local ends = 0

local function wrap(text: string): { string }
    local out = {}
    for row in string.gmatch(text, "[^\r\n]+") do
        local line = ""
        for word in string.gmatch(row, "%S+") do
            if line ~= "" and #line + #word > 35 then
                table.insert(out, line)
                line = word
            elseif line == "" then
                line = word
            else
                line ..= " " .. word
            end
        end
        table.insert(out, line)
    end
    return out
end

on("map_start", function()
    local map = world.map_info()
    local text = map and map.local_name and assets.read_text(`ui/story/{map.local_name}.txt`) or ""
    lines = wrap(text)
    ends = game.time() + 3 + #text / 14
end)

on("load", function()
    ends = 0
end)

on("ui_draw", function()
    if game.time() > ends then
        return
    end
    local step = math.min(0.05, 0.59 / math.max(1, #lines))
    local top = math.min(0.38 - #lines * step / 2, 0.61 - #lines * step)
    for i, line in lines do
        ui.text(0.5, top + i * step, line, { size = 0.034, align = "center" })
    end
end)
