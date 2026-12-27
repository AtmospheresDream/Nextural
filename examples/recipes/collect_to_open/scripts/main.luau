local door = "9"
local boxes = {}
local waiting = false

on("map_start", function()
    boxes = world.find("ammo_shell")
    waiting = true
end)

on("tick", function()
    if not waiting then
        return
    end
    for _, box in boxes do
        if box.alive then
            return
        end
    end
    world.trigger(door)
    waiting = false
end)
