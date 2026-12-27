local sync = require("zt/sync")
local monsters = {}
local kills = 0

local function watch(thing)
    if net.state() ~= "joined" and string.match(thing.kind, "^beast_") then
        table.insert(monsters, thing)
    end
end

on("spawn", watch)
on("map_start", function()
    kills = 0
    table.clear(monsters)
    if net.state() == "joined" then return end
    for _, thing in world.find("*") do watch(thing) end
end)

on("tick", function()
    if net.state() == "joined" then return end
    for index = #monsters, 1, -1 do
        if monsters[index].kind == "player" then
            table.remove(monsters, index)
        elseif not monsters[index].alive then
            table.remove(monsters, index)
            kills += 1
        end
    end
    if net.is_host() then sync.var("kills", kills) end
end)

on("ui_draw", function()
    local total = sync.var("kills", nil) or kills
    ui.text(0.04, 0.43, "Total kills: " .. total)
end)
