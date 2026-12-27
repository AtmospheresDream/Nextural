local range = 1500
local aspect = 16 / 9
local monsters = {}
local nextSearch = 0

local function dot(x, y, colour)
    ui.rect(0.89 + x - 0.004, 0.5 + (y - 0.004) * aspect, 0.008, 0.008 * aspect, colour)
end

on("map_start", function() nextSearch = 0 end)

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    if game.time() >= nextSearch then
        nextSearch = game.time() + 1
        table.clear(monsters)
        for _, thing in world.find("*") do
            if string.match(thing.kind, "^beast_") then table.insert(monsters, thing) end
        end
    end
    local angle = math.rad(visitor.ori.x)
    local position = visitor.pos
    ui.rect(0.82, 0.5 - 0.07 * aspect, 0.14, 0.14 * aspect, 0x101921CF)
    dot(0, 0, 0xFFFFFFFF)
    for _, monster in monsters do
        if not monster.alive then continue end
        local offset = monster.pos - position
        if vector.magnitude(offset) > range then continue end
        local right = offset.x * math.cos(angle) - offset.z * math.sin(angle)
        local down = offset.x * math.sin(angle) + offset.z * math.cos(angle)
        dot(right * 0.065 / range, down * 0.065 / range, 0xFF3535FF)
    end
end)
