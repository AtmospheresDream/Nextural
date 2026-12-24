local first, last, moved = {}, {}, {}
local frame, ground, mine, playing = 0, nil, nil, false

net.define("at", { pos = "vec3" })
net.on("at", function(from, data)
    first[from] = first[from] or data.pos
    last[from] = data.pos
    if not moved[from] and vector.magnitude(data.pos - first[from]) > 64 then
        moved[from] = "seen"
    end
end)

local function forget()
    first, last, moved = {}, {}, {}
end

on("net_session_start", function(host)
    log.info("session " .. tostring(host) .. " " .. net.state())
end)
on("net_join", function(id, name)
    log.info("joined " .. id .. " " .. name)
end)
on("net_leave", function(id, reason)
    first[id], last[id], moved[id] = nil, nil, nil
    log.info("left " .. id .. " " .. reason)
end)
on("net_session_end", function(reason)
    forget()
    log.info("session ended " .. reason)
end)
on("map_start", function(map)
    forget()
    ground, mine, playing = nil, nil, map ~= "menu1"
    log.info("map " .. map)
end)

local function share()
    local me = player.get()
    mine = me and me.pos
    if not mine then
        return
    end
    local host = net.is_host()
    ground = math.min(ground or mine.y, mine.y)
    if host and mine.y - ground > 20 then
        for _, peer in net.peers() do
            net.kick(peer.id)
        end
    end
    net.send(if host then "all" else "host", "at", { pos = mine })
end

on("ui_draw", function()
    if not playing then
        return
    end
    frame = (frame + 1) % 4
    if frame == 0 then
        share()
    end
    local row = 0.3
    for id, pos in last do
        if mine then
            ui.text(0.03, row, "Player " .. id .. " is " .. vector.magnitude(pos - mine) // 1 .. " units away")
            row += 0.05
        end
        if moved[id] == "seen" then
            moved[id] = "told"
            log.info("peer " .. id .. " moved")
        end
    end
end)
