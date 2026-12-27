local kind = "beast_minibrute"
local name = "The Warden"
local range = 1800
local boss = nil
local full = 0
local seen = false

on("map_start", function()
    boss = world.find(kind)[1]
    full = boss and boss.hp
    seen = false
end)

on("ui_draw", function()
    local visitor = player.get()
    if not boss or not boss.alive or not visitor or not visitor.alive then
        return
    end
    if vector.magnitude(visitor.pos - boss.pos) <= range then
        seen = true
    end
    if seen then
        ui.text(0.5, 0.18, name, { align = "center" })
        ui.rect(0.35, 0.23, 0.3, 0.02, 0x201415FF)
        ui.rect(0.35, 0.23, 0.3 * boss.hp / full, 0.02, 0xED412BFF)
    end
end)
