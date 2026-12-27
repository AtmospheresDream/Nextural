local on = require("level")("slimeline")

local TARGET = 25
local WHITE, GREY, GOLD, GREEN, RED = 0xFFFFFFFF, 0xB8B8C8FF, 0xFFC45CFF, 0x7CFF6BFF, 0xFF6B5CFF

local state = "off"
local clock, started = 0, 0
local splits: { number } = {}
local best: { [any]: any }? = nil
local note, note_color, note_left = "", WHITE, 0
local record = false

local function in_start(p: vector): boolean
    return p.x < 0 and p.z > 0 and p.y < 600
end

local GATES = {
    { name = "LEDGE", sound = "41", hit = function(p: vector) return p.z < -4160 end },
    { name = "TOP", sound = "42", hit = function(p: vector) return p.y > 620 and p.x > 200 end },
    { name = "TURN", sound = "44", hit = function(p: vector) return p.z > -640 and p.x > 64 and p.y > 620 end },
    { name = "FINISH", sound = "43", hit = function(p: vector) return p.z < -5120 and p.y > 1060 end },
}

local function format(t: number): string
    local cents = math.floor(t * 100 + 0.5)
    return string.format("%d:%02d.%02d", cents // 6000, cents // 100 % 60, cents % 100)
end

local function difference(t: number, than: number): (string, number)
    local d = t - than
    return string.format("%+.2f", d), if d < 0 then GREEN else RED
end

local function pass(gate)
    table.insert(splits, clock)
    world.trigger(gate.sound)
    local old = if best then best[#splits] else nil
    note, note_color, note_left = gate.name .. "  " .. format(clock), WHITE, 3
    if old then
        local text, color = difference(clock, old)
        note, note_color = note .. "  " .. text, color
    end
    log.info(gate.name, format(clock))
    if #splits < #GATES then
        return
    end
    state = "done"
    record = not best or clock < best[#GATES]
    if record then
        best = splits
        local saved, reason = store.set("best_long", splits)
        if not saved then
            log.warn("Best time not saved", reason)
        end
    end
end

on("map_start", function()
    state = "off"
    best = store.get("best_long") :: any
end)

on("load", function()
    state = "off"
    local saved = store.get("best_long") :: any
    if best and (not saved or best[#GATES] < saved[#GATES]) then
        store.set("best_long", best)
    else
        best = saved
    end
end)

on("tick", function(dt: number)
    local me = player.get()
    local p = me and me.pos
    if not p then
        return
    end
    if in_start(p) then
        state, clock, splits, note_left = "ready", 0, {}, 0
    elseif state == "ready" then
        state, started = "run", game.time()
    end
    note_left -= dt
    if state == "run" then
        clock = game.time() - started
        local gate = GATES[#splits + 1]
        if gate.hit(p) then
            pass(gate)
        else
            for later = #splits + 2, #GATES do
                if GATES[later].hit(p) then
                    note, note_color, note_left = "MISSED " .. gate.name .. ", GO BACK", RED, 3
                end
            end
        end
    end
end)

on("ui_draw", function()
    if state == "off" then
        return
    end
    local goal = if best then best[#GATES] else TARGET
    ui.rect(0.29, 0.02, 0.42, 0.13, 0x00000099)
    ui.text(0.52, 0.03, format(clock), { size = 0.07, color = if state == "done" then GOLD else WHITE, align = "center" })
    ui.text(0.507, 0.108, (if best then "BEST " else "BEAT ") .. format(goal), { size = 0.025, color = GREY, align = "center" })
    if state == "ready" then
        ui.text(0.515, 0.16, "THE CLOCK STARTS AT THE DOOR", { size = 0.022, color = GOLD, align = "center" })
    elseif state == "done" then
        ui.text(0.515, 0.16, if record then "NEW BEST TIME" else note, { size = 0.025, color = if record then GOLD else note_color, align = "center" })
        ui.text(0.53, 0.21, "PAD: RUN AGAIN    BUTTON: LEAVE", { size = 0.025, color = WHITE, align = "center" })
    elseif note_left > 0 then
        ui.text(0.515, 0.16, note, { size = 0.022, color = note_color, align = "center" })
    end
end)
