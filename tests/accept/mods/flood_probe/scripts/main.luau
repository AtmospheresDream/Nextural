net.define("hit", { n = "u32" })
net.define("bulk", { a = "str", b = "str", c = "str", d = "str", e = "str", f = "str", g = "str" })
net.define("seq", { n = "u32" }, { reliable = true })
net.define("beat", { honest = "u32", other = "u32", spam = "u32", tick = "u32", wrong = "u32" })

local spam, wrong = 0, 0
local sent, answered, frames, playing = 0, 0, 0, false
local asked: { [number]: number } = {}
local late: { string } = {}
local last: { [number]: number } = {}

local function count()
    spam += 1
end

net.on("hit", count)
net.on("bulk", count)
net.on("seq", function(from, data)
    if data.n ~= (last[from] or 0) + 1 then
        wrong += 1
    end
    last[from] = data.n
    if from == 2 then
        local tick = math.round(game.time() * 60)
        net.send(from, "beat", { honest = data.n, other = last[3] or 0, spam = spam, tick = tick, wrong = wrong })
    end
end)
net.on("beat", function(_, data)
    while answered < math.min(data.honest, sent) do
        answered += 1
        table.insert(late, asked[answered] .. ":" .. frames - asked[answered])
        asked[answered] = nil
    end
end)
on("net_session_start", function(host)
    sent, answered = 0, 0
    asked, late = {}, {}
    log.info("session " .. tostring(host) .. " " .. net.state())
end)
on("net_join", function(id, name)
    last[id] = 0
    log.info("joined " .. tostring(id) .. " " .. name)
end)
on("net_leave", function(id, reason)
    log.info("left " .. tostring(id) .. " " .. reason)
end)
on("net_session_end", function(reason)
    log.info("session ended " .. reason)
end)
on("map_start", function(map)
    playing = map ~= "menu1"
    log.info("map " .. map)
end)
on("ui_draw", function()
    if not playing then
        return
    end
    frames += 1
    if net.is_host() then
        if frames % 60 == 0 then
            log.info("drew")
        end
        return
    end
    if net.state() ~= "joined" then
        return
    end
    if frames % 5 == 0 and net.send("host", "seq", { n = sent + 1 }) then
        sent += 1
        asked[sent] = frames
    end
    if frames % 60 == 0 then
        local waiting = asked[answered + 1]
        log.info("late " .. frames .. " " .. (if waiting then frames - waiting else 0) .. " " .. table.concat(late, " "))
        late = {}
    end
end)
