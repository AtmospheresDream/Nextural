local range = 8192

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    local eye, direction = player.view()
    if not eye or not direction then return end
    local _, _, thing = world.raycast(eye, eye + direction * range, visitor)
    if not thing then return end
    local name = thing.kind
    local health = thing.hp
    if health then
        name ..= "  " .. math.ceil(health) .. " HP"
    end
    ui.text(0.96, 0.77, name, { align = "right" })
end)
