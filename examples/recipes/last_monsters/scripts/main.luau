local limit = 3
local directions = { "ahead", "right", "behind", "left" }
local monsters = {}
local nextSearch = 0

on("map_start", function() nextSearch = 0 end)

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    if game.time() >= nextSearch then
        nextSearch = game.time() + 1
        table.clear(monsters)
        local things = world.find("*")
        if #things == 256 then return end
        for _, thing in things do
            if string.match(thing.kind, "^beast_") then table.insert(monsters, thing) end
        end
    end
    if #monsters > limit then return end
    local nearest = nil
    local distance = math.huge
    for _, monster in monsters do
        if not monster.alive then continue end
        local offset = monster.pos - visitor.pos
        if vector.magnitude(offset) < distance then
            nearest = offset
            distance = vector.magnitude(offset)
        end
    end
    if not nearest then return end
    local angle = math.deg(math.atan2(nearest.x, -nearest.z)) + visitor.ori.x
    local direction = directions[math.round(angle / 90) % 4 + 1]
    ui.text(0.04, 0.5, "Nearest: " .. math.round(distance) .. " " .. direction)
end)
