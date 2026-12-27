local sync = require("zt/sync")
local size = 0.022
local kills = {}

local function setScore(number, count)
    kills[number] = count
    if net.is_host() then
        sync.var("kills" .. number, count)
    end
end

on("map_start", function()
    table.clear(kills)
    for _, peer in net.peers() do setScore(peer.id, 0) end
end)

on("net_session_start", function(isHost)
    if not isHost then return end
    for number, count in kills do setScore(number, count) end
end)

on("net_leave", function(number) setScore(number, 0) end)

on("death", function(thing, killer)
    if net.state() == "joined" or not killer then return end
    if not string.match(thing.kind, "^beast_") then return end
    local number = killer.peer
    if net.state() == "none" and killer == player.get() then number = 1 end
    if number then setScore(number, (kills[number] or 0) + 1) end
end)

on("ui_draw", function()
    local players = net.peers()
    if not net.self() then players = { { id = 1, name = "You" } } end
    for row, peer in players do
        local count = sync.var("kills" .. peer.id, nil) or kills[peer.id] or 0
        local label = peer.name .. ": " .. count
        ui.text(0.22, 0.18 + row * 0.03, label, { size = size })
    end
end)
