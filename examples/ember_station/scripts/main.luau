log.info("Campaign template: supply all three custom maps before choosing New.")

local arrival = assets.read_text("assets/data/ember_station/arrival.txt")
local message = if arrival then string.match(arrival, "^[^\r\n]+") else nil
local shown_until = 0

on("map_start", function(map)
    local previous = store.get("visits")
    local visits = if type(previous) == "number" then previous + 1 else 1
    local saved, reason = store.set("visits", visits)
    if not saved then
        log.warn("Could not save visit count", reason)
    end
    log.info("Entered", map, "visit", visits)
    shown_until = game.time() + 8
end)

on("ui_draw", function()
    if game.time() < shown_until then
        ui.text(0.5, 0.4, message or "Welcome to Ember Station.", { align = "center" })
    end
end)
