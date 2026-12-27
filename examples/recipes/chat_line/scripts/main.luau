local warning = 50
local recovery = 100
local seconds = 4
local ready = true
local calls = {}
net.define("help", { who = "u8" }, { reliable = true })
net.on("help", function(from, message)
    local who = if net.is_host() then from else message.who
    if net.is_host() then net.send("all", "help", { who = from }) end
    if who ~= net.self() then calls[who] = game.time() + seconds end
end)

on("net_leave", function(who) calls[who] = nil end)
on("map_start", function()
    table.clear(calls)
    ready = true
end)

on("tick", function()
    local visitor = player.get()
    if not net.self() or not visitor or not visitor.alive then return end
    if visitor.hp > recovery then ready = true end
    if not ready or visitor.hp >= warning then return end
    ready = false
    local destination = if net.is_host() then "all" else "host"
    net.send(destination, "help", { who = net.self() })
end)

on("ui_draw", function()
    for _, peer in net.peers() do
        if game.time() < (calls[peer.id] or 0) then
            ui.text(0.5, 0.35 + peer.id * 0.04, peer.name .. " needs help", { align = "center" })
        end
    end
end)
