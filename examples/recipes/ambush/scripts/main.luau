local distance = 352
local shotgun = nil
local touched = false

on("map_start", function(map)
    touched = false
    shotgun = nil
    if map == "practice__yard" then
        shotgun = world.find("gun_shotgun")[1]
    end
end)

on("pickup", function(visitor, item)
    if item == shotgun then
        touched = true
    end
end)

on("tick", function()
    if touched and not shotgun.alive then
        touched = false
        world.spawn("beast_brute", vector.create(-distance, 80, -448))
        world.spawn("beast_brute", vector.create(distance, 80, -448))
    end
end)
