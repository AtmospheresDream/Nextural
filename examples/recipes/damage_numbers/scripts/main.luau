local seconds = 1
local rise = 0.15
local hits = {}
local numbers = {}

on("map_start", function()
    table.clear(hits)
    table.clear(numbers)
end)

on("tick", function() table.clear(hits) end)

on("damage", function(monster, info)
    if monster.awake == nil or not monster.alive then return end
    local hit = hits[monster.id]
    if not hit or hit.target ~= monster then
        hit = { target = monster, position = monster.pos, start = game.time(), amount = 0 }
        hits[monster.id] = hit
        table.insert(numbers, hit)
    end
    hit.amount += info.amount
end)

on("ui_draw", function()
    local now = game.time()
    while numbers[1] and now - numbers[1].start >= seconds do
        table.remove(numbers, 1)
    end
    for _, hit in numbers do
        local x, y = ui.project(hit.position)
        if not x or not y then continue end
        local height = y - rise * (now - hit.start)
        ui.text(x, height, tostring(math.round(hit.amount)), { align = "center" })
    end
end)
