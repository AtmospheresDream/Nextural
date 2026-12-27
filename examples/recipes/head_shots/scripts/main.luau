local head = nil

on("map_start", function()
    head = nil
end)

on("tick", function()
    head = nil
end)

on("damage", function(thing, info)
    if thing.awake == nil then return end
    if info.kind == "head" then
        head = thing
    elseif info.kind == "shot" then
        local hitHead = head == thing
        head = nil
        if not hitHead then return false end
    end
    return nil
end)
