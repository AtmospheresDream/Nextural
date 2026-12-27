local recovery = 50
local maximumFactor = 1.3
local ready = true
local saved = false

on("map_start", function()
    ready = true
    saved = false
end)

on("tick", function()
    saved = false
end)

on("damage", function(thing, info)
    if thing ~= player.get() or not thing.alive then return end
    if saved then return false end
    if not ready then return end
    local worstHit = math.ceil(info.amount * maximumFactor)
    if worstHit < thing.hp then return end
    if not thing:set_hp(recovery) then return end
    ready = false
    saved = true
    ui.message("Second chance!")
    return false
end)
