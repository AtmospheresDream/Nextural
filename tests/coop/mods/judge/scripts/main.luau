local format = string.format
local cone = math.cos(math.rad(55))
local head = vector.create(0, 48, 0)
local eyes = vector.create(0, 61, 0)
local monsters, byId, hits = {}, {}, {}
local cursor, nextCount, second = 1, 10, 0
local views, rays, length = nil, 0, 0

local function watching()
    local state = net.state()
    return state == "none" or state == "hosting"
end

local function place(pos)
    return format("%.0f,%.0f,%.0f", pos.x, pos.y, pos.z)
end

local function players()
    if views then
        return views
    end
    views = {}
    local me = player.get()
    for _, ent in world.find("player") do
        local pos = ent.pos
        local eye, dir
        if ent == me then
            eye, dir = player.view()
        elseif pos then
            local ori = ent.ori
            if ori then
                local yaw, pitch = math.rad(ori.x), math.rad(ori.y)
                local flat = math.cos(pitch)
                eye = pos + eyes
                dir = vector.create(-math.sin(yaw) * flat, math.sin(pitch), -math.cos(yaw) * flat)
            end
        end
        if pos then
            table.insert(views, { ent = ent, pos = pos, eye = eye, dir = dir })
        end
    end
    return views
end

local function clear(view, point, ent)
    local delta = point - view.eye
    local distance = vector.magnitude(delta)
    if vector.dot(delta, view.dir) < cone * distance then
        return false
    end
    if rays >= 64 or distance > 32767 or length + distance > 262143 then
        return nil
    end
    rays += 1
    length += distance
    local hit, _, body = world.raycast(view.eye, point, view.ent)
    return not hit or body == ent
end

local function sight(m)
    local nearest, angle, seen, met = math.huge, -1, 0, math.huge
    for _, view in players() do
        local distance = vector.magnitude(m.pos - view.pos)
        if distance < nearest then
            nearest, angle = distance, -1
            if view.eye then
                local delta = m.pos - view.eye
                local dot = vector.dot(delta, view.dir) / math.max(vector.magnitude(delta), 0.001)
                angle = math.deg(math.acos(math.clamp(dot, -1, 1)))
            end
        end
        if view.eye and distance < met then
            local middle = clear(view, m.pos, m.ent)
            local top = middle or clear(view, m.pos + head, m.ent)
            if top then
                seen, met = 1, distance
            elseif seen == 0 and (middle == nil or top == nil) then
                seen = -1
            end
        end
    end
    return seen, nearest == math.huge and -1 or nearest, angle, met
end

local function observe(m, now, born)
    local seen, distance, angle, met = sight(m)
    if born then
        log.info(format("BORN id=%d kind=%s t=%.3f dist=%.0f seen=%d angle=%.1f", m.ent.id, m.kind, now, distance, seen, angle))
    end
    if seen == 1 and not m.met then
        m.met = true
        log.info(format("MET id=%d kind=%s age=%.3f dist=%.0f", m.ent.id, m.kind, now - m.born, met))
    end
    if seen == -1 then
        return
    end
    if seen == 1 or not m.ent.awake then
        m.since, m.stuck = nil, false
    elseif not m.since then
        m.since, m.anchor = now, m.pos
    elseif not m.stuck and now - m.since >= 6 then
        m.stuck = true
        log.info(format("STUCK id=%d kind=%s t=%.3f pos=%s", m.ent.id, m.kind, now, place(m.pos)))
    end
end

local function forget(m)
    local last = monsters[#monsters]
    monsters[m.slot] = last
    last.slot = m.slot
    monsters[#monsters] = nil
    byId[m.ent.id] = nil
end

on("map_start", function()
    monsters, byId, hits = {}, {}, {}
    cursor, nextCount, second = 1, 10, 0
    views, rays, length = nil, 0, 0
end)

on("spawn", function(ent)
    if not watching() or ent.awake == nil then
        return
    end
    local pos = ent.pos
    if not pos then
        return
    end
    if byId[ent.id] then
        forget(byId[ent.id])
    end
    local now = game.time()
    local m = { ent = ent, kind = ent.kind, born = now, pos = pos, slot = #monsters + 1 }
    monsters[m.slot], byId[ent.id] = m, m
    observe(m, now, true)
end)

local function who(ent)
    if not ent then
        return "nobody"
    end
    if ent == player.get() then
        return "own"
    end
    return ent.kind == "player" and "friend" or "nobody"
end

on("damage", function(ent, info)
    if not watching() then
        return
    end
    local m = byId[ent.id]
    if m and m.ent == ent then
        m.how, m.hit = info.kind, game.time()
    elseif ent.kind == "player" then
        local h = hits[ent.id]
        if not h then
            h = { ent = ent, who = who(ent), raw = 0, kinds = {} }
            hits[ent.id] = h
        end
        h.raw += info.amount
        h.kinds[info.kind] = (h.kinds[info.kind] or 0) + info.amount
    end
end)

on("death", function(ent, killer)
    local m = byId[ent.id]
    if not m or not watching() or m.ent ~= ent then
        return
    end
    local now = game.time()
    local how = m.hit and now - m.hit <= 0.034 and m.how or "unknown"
    log.info(format("DEAD id=%d kind=%s age=%.3f how=%s who=%s", ent.id, m.kind, now - m.born, how, who(killer)))
    forget(m)
end)

local function reportHits()
    for id, h in hits do
        local kinds = {}
        for kind, amount in h.kinds do
            table.insert(kinds, format("%s:%.2f", kind, amount))
        end
        table.sort(kinds, function(a, b) return a < b end)
        log.info(format("HURT t=%d id=%d who=%s raw=%.2f kinds=%s hp=%.1f",
            second, id, h.who, h.raw, table.concat(kinds, ","), h.ent.hp or -1))
    end
    table.clear(hits)
end

local function count(now)
    local positions = {}
    for _, view in players() do
        table.insert(positions, format("%d:%s", view.ent.id, place(view.pos)))
    end
    local live = 0
    for _, m in monsters do
        if m.ent.alive then
            live += 1
        end
    end
    log.info(format("NOW t=%.3f live=%d all=%d players=%s", now, live, #world.find("*"), table.concat(positions, " ")))
end

on("tick", function()
    if not watching() then
        return
    end
    views, rays, length = nil, 0, 0
    local now = game.time()
    if now >= second + 1 then
        reportHits()
        second = math.floor(now)
    end
    for i = #monsters, 1, -1 do
        local m = monsters[i]
        local pos = m.ent.pos
        if pos then
            m.missing = false
            local moved = vector.magnitude(pos - m.pos)
            if moved > 300 and m.ent.alive then
                log.info(format("JUMPED id=%d kind=%s t=%.3f dist=%.0f pos=%s", m.ent.id, m.kind, now, moved, place(pos)))
            end
            if m.since and vector.magnitude(pos - m.anchor) >= 40 then
                m.anchor, m.since, m.stuck = pos, now, false
            end
            m.pos = pos
        elseif m.missing then
            forget(m)
        else
            m.missing = true
        end
    end
    for i = 1, math.min(4, #monsters) do
        if cursor > #monsters then
            cursor = 1
        end
        local m = monsters[cursor]
        cursor += 1
        if m.ent.alive then
            observe(m, now, false)
        end
    end
    if now >= nextCount then
        count(now)
        nextCount = (math.floor(now / 10) + 1) * 10
    end
end)

on("map_end", function()
    if watching() then
        reportHits()
    end
end)
