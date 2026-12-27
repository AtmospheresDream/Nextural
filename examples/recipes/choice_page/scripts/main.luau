local seconds = 2
local walk = 128
local page = nil

on("map_start", function()
    local visitor = player.get()
    page = visitor and { start = visitor.pos, facing = visitor.ori.x }
end)

on("tick", function()
    if not page then return end
    local visitor = player.get()
    if not visitor or not visitor.alive or vector.magnitude(visitor.pos - page.start) > walk then
        page = nil
        return
    end
    local turn = math.sin(math.rad(visitor.ori.x - page.facing))
    local gun = if turn > 0.25 then "gun_subgun" elseif turn < -0.25 then "gun_launcher" else nil
    if gun ~= page.choice then page.since = game.time() end
    page.choice = gun
    if not gun or game.time() - page.since < seconds then return end
    player.give(gun)
    page = nil
end)

on("ui_draw", function()
    if not page then return end
    ui.rect(0.2, 0.7, 0.6, 0.13, 0x101921EF)
    ui.text(0.22, 0.72, "Look left: submachine gun", { size = 0.022 })
    ui.text(0.78, 0.72, "Right: launcher", { size = 0.022, align = "right" })
    if not page.choice then return end
    local side = if page.choice == "gun_launcher" then 0.54 else 0.22
    local held = game.time() - page.since
    ui.rect(side, 0.79, 0.24 * held / seconds, 0.015, 0xFFD040FF)
end)
