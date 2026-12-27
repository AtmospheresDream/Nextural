local door = vector.create(0, 80, -32)
local waiting = false

on("map_start", function(map)
    waiting = map == "practice__yard"
end)

on("tick", function()
    local visitor = player.get()
    if waiting and visitor and vector.magnitude(visitor.pos - door) < 480 then
        ui.message("Three brutes in the yard. The shed holds a first-aid kit.")
        waiting = false
    end
end)
