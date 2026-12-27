local seconds = 4
local total = 0
local shownUntil = 0

on("map_start", function()
    shownUntil = 0
end)

on("secret_found", function(count)
    local map = world.map_name()
    local secrets = store.get("secrets") or {}
    secrets[map] = math.max(secrets[map] or 0, count)
    local saved, reason = store.set("secrets", secrets)
    if not saved then
        ui.message(reason)
        return
    end
    total = 0
    for _, found in secrets do
        total += found
    end
    shownUntil = game.time() + seconds
end)

on("ui_draw", function()
    if game.time() < shownUntil then
        ui.text(0.96, 0.285, "Secrets: " .. total, { align = "right" })
    end
end)
