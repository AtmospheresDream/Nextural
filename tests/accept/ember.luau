local savedActor, savedPosition
local visitedA = false
local sampleJump = false
local previousY
local stable = 0

local function ofClass(kind)
    local matches = world.find(kind)
    return if #matches > 0 then matches else world.find(string.lower(kind))
end

on("map_start", function(map)
    local name = world.map_info().local_name
    log.info("map " .. map)
    savedActor = nil
    sampleJump = name == "ember_a" and not visitedA
    previousY = nil
    stable = 0
    local expected = if name == "ember_a" then 431 elseif name == "ember_b" then 719 else 8250
    local kind = if name == "ember_boss" then "xFrogBoss" else "xUndead"
    local _, skill = game.skill()
    log.info("skill " .. tostring(skill))
    local count = 0
    for _, ent in ofClass(kind) do
        log.info(name .. " " .. kind .. " hp=" .. tostring(ent.hp))
        if ent.hp == expected then
            count += 1
            savedActor = ent
        end
    end
    if name == "ember_b" then
        local brutes = ofClass("xBrute")
        if #brutes == 0 and player.get() then
            local brute = world.spawn("xBrute", player.get().pos + vector.create(128, 0, 0))
            if brute then table.insert(brutes, brute) end
        end
        for _, brute in brutes do log.info("brute hp=" .. tostring(brute.hp)) end
    end
    if name == "ember_a" and not visitedA then
        visitedA = true
        if count == 1 and savedActor:set_hp(217) then
            log.info("before slot hp=" .. tostring(savedActor.hp))
        end
    end
end)

on("tick", function()
    if not sampleJump then return end
    local p = player.get()
    if not p or not p.pos then return end
    local y = p.pos.y
    if previousY then
        local dy = y - previousY
        if stable >= 10 and dy > 0.5 then
            log.info("jump first dy=" .. tostring(dy))
        end
        stable = if math.abs(dy) < 0.01 then stable + 1 else 0
    end
    previousY = y
end)

on("save", function(slot)
    log.info("saved " .. tostring(slot))
    if slot == 0 and savedActor and savedActor.alive then
        savedPosition = savedActor.pos
        log.info("saved hp=" .. tostring(savedActor.hp))
        if savedActor:set_hp(101) then log.info("after slot hp=" .. tostring(savedActor.hp)) end
    end
end)

on("load", function(slot)
    log.info("loaded " .. tostring(slot))
    for _, ent in ofClass("xUndead") do
        if savedPosition and ent.pos and vector.magnitude(ent.pos - savedPosition) <= 1 then
            log.info("restored hp=" .. tostring(ent.hp))
        end
    end
end)

on("map_end", function(map, reason)
    log.info("end " .. map .. " " .. reason)
end)
