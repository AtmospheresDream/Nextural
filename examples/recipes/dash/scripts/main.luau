local interval = 0.3
local waitTime = 1
local speed = 1200
local firstTap = nil
local ready = 0

on("map_start", function()
    firstTap = nil
    ready = 0
end)

on("input", function(action, down)
    if action ~= "forward" or not down then return end
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    local now = game.time()
    if now < ready then return end
    if not firstTap or now > firstTap + interval then
        firstTap = now
        return
    end
    local angle = math.rad(visitor.ori.x)
    local forward = vector.create(-math.sin(angle), 0, -math.cos(angle))
    visitor:push(forward * speed)
    firstTap = nil
    ready = now + waitTime
end)
