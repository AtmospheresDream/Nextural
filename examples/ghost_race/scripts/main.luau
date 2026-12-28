local toggle = "nightvision"
local shown = true
local best, gates, last, split
local cyan = 0x63EAFDFF
local up = vector.create(0, 76, 0)

on("map_start", function()
    best, gates, last, split = nil, {}, nil, ""
    best = ghost.race(108000, "best")
    if not best or best < 4 then return end
    for i = 1, 3 do
        local step = math.floor(best * i / 4)
        local at = ghost.pose(step)
        local a = ghost.pose(math.max(1, step - 6))
        local b = ghost.pose(math.min(best, step + 6))
        if at and a and b and vector.magnitude(b - a) > 1 then
            table.insert(gates, {at = at, dir = b - a, step = step, number = i})
        end
    end
end)

on("input", function(action, down)
    if down and action == toggle and ghost.status() ~= "off" then
        shown = not shown
    end
end)

on("tick", function()
    if not gates or #gates == 0 or ghost.status() ~= "recording" then return end
    local me = player.get()
    local pos = me and me.pos
    local steps = game.steps()
    if not pos or not steps then return end
    for i = 1, #gates do
        local gate = gates[i]
        if last and vector.dot(last - gate.at, gate.dir) < 0 and vector.dot(pos - gate.at, gate.dir) >= 0
            and vector.magnitude(pos - gate.at) <= 96 then
            split = string.format("   %d%%  %+.2f", gate.number * 25, (steps - gate.step) / 60)
            for _ = 1, i do table.remove(gates, 1) end
            break
        end
    end
    last = pos
end)

local function drawRunner(pos, ori)
    local x, top = ui.project(pos + up)
    local _, bottom = ui.project(pos - up)
    if not x or not top or not bottom then return end
    local h = math.abs(bottom - top)
    if h < 0.008 or h > 0.65 then return end
    local w = h * 0.22
    top = math.min(top, bottom)
    ui.rect(x - w * 0.22, top, w * 0.44, h * 0.18, 0xBEF9FFB0)
    ui.rect(x - w * 0.5, top + h * 0.21, w, h * 0.32, 0x63EAFD88)
    ui.rect(x - w * 0.36, top + h * 0.53, w * 0.30, h * 0.47, 0x63EAFD77)
    ui.rect(x + w * 0.06, top + h * 0.53, w * 0.30, h * 0.47, 0x63EAFD77)
    local yaw, pitch = math.rad(ori.x), math.rad(ori.y)
    local forward = vector.create(-math.sin(yaw), 0, -math.cos(yaw)) * math.cos(pitch)
    local aim = forward + vector.create(0, math.sin(pitch), 0)
    local hand = pos + vector.create(0, 24, 0)
    for i = 1, 5 do
        local u, v = ui.project(hand + aim * (i * 12))
        if u and v then ui.rect(u - w * 0.1, v, w * 0.2, h * 0.06, 0xBEF9FFA0) end
    end
end

on("ui_draw", function()
    if not shown then return end
    local status = ghost.status()
    if not status or status == "off" then return end
    local text = "Practice   "
    if status == "recording" and best then
        local pos, ori = ghost.pose()
        if pos and ori then drawRunner(pos, ori) end
        text ..= if best > 0 then string.format("Best %.2f", best / 60) else "First run"
        text ..= split
    elseif status == "full" then
        text ..= "Track full"
    elseif status == "invalid" then
        text ..= "Run interrupted"
    elseif status == "error" then
        text ..= "Cannot read or write the track"
    else
        text ..= if status == "saved" then "Ghost saved" else "Best kept"
    end
    ui.text(0.5, 0.045, text, {size = 0.024, color = cyan, align = "center"})
end)
