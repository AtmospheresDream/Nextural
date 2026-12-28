local on = require("level")("silo")

local WINDOW = 1.5
local SILENT = 3
local BLUE, ORANGE = 1, 2
local NAME = { "BLUE", "ORANGE" }
local WHITE = 0xFFFFFFFF
local COLOUR = { 0x63B0FFFF, 0xFFA64DFF }
local OUTWARD = { -1, 1 }
local FIELD = { { "35", "36" }, { "37", "38" } }
local FIELD_LASTS = 12
local LIGHT = { "33", "34" }
local UNLIT_Y, LIT_Y = 364, 396

local clock = 0
local ticks = 0
local lamps = {}
local memory = {}
local lampOut = { false, false }
local lightOn = {}
local raise = { 0, 0 }
local due = 0
local gate
local asked = false
local alone = { false, false }
local lit = { -100, -100 }
local presses = 0
local atButton = false
local heard = -100
local others = {}
local names = {}
local crew = 1
local ready = { false, false }
local at = 0
local by = 0
local orange = 0

net.define("here", {
    ready = "bool",
    presses = "u8",
    open = "bool",
    at = "u8",
    by = "u8",
    orange = "u8",
}, { reliable = false })

local function linked(): boolean
    return clock - heard < SILENT
end

local function mine(): number
    return net.state() == "joined" and ORANGE or BLUE
end

local function isLit(side: number): boolean
    return clock - lit[side] < WINDOW
end

local function gateOpen(): boolean
    local p = gate and gate.pos
    return asked or (p ~= nil and math.abs(p.x) > 150)
end

local function openGate()
    if not gateOpen() then
        asked = true
        world.trigger("50")
        ui.message("Two-man rule met. The silo is open.")
    end
end

local function scan()
    lamps, memory, gate = {}, {}, nil
    lightOn = {}
    raise = { clock, clock }
    asked = false
    alone = { false, false }
    lit = { -100, -100 }
    lampOut = { false, false }
    for _, e in world.find("*") do
        local p = e.pos
        if p then
            if math.abs(p.z - 768) < 4 and math.abs(p.y - 512) < 4 and math.abs(p.x) > 1010 and math.abs(p.x) < 1034 then
                lamps[p.x < 0 and BLUE or ORANGE] = e
            elseif math.abs(p.z - 768) < 4 and p.y > UNLIT_Y - 8 and p.y < LIT_Y + 8 and math.abs(math.abs(p.x) - 1200) < 4 then
                memory[p.x < 0 and BLUE or ORANGE] = e
            elseif math.abs(p.z + 864) < 8 and math.abs(p.y - 192) < 8 and p.x > 0 then
                gate = e
            end
        end
    end
end

local function setLight(side: number, want: boolean)
    local saved = memory[side]
    if lightOn[side] == nil then
        lightOn[side] = saved ~= nil and saved.pos.y > (UNLIT_Y + LIT_Y) / 2
        alone[side] = lightOn[side]
    elseif lightOn[side] ~= want then
        lightOn[side] = want
        world.trigger(LIGHT[side])
        if saved then
            saved:set_pos(vector.create(OUTWARD[side] * 1200, want and LIT_Y or UNLIT_Y, 768))
        end
    end
end

local function holdFields(side: number)
    for n = 1, 2 do
        if clock >= raise[n] then
            raise[n] = clock + FIELD_LASTS + 0.3
            world.trigger(FIELD[side][n])
            if raise[3 - n] <= clock then
                raise[3 - n] = clock + FIELD_LASTS / 2
            end
            return
        end
    end
end

local function inWing(side: number, p: vector): boolean
    return p.x * OUTWARD[side] > 880 and p.z > -840 and p.z < 1030
end

local function press(side: number)
    if not linked() then
        alone[side] = true
    elseif side == mine() and (atButton or net.is_host()) then
        presses = (presses + 1) % 256
        lit[side] = clock
    end
end

net.on("here", function(from, data)
    local inside, map = pcall(world.map_info)
    if not inside or map.local_name ~= "silo" then
        return
    end
    if not net.is_host() and from ~= 1 then
        return
    end
    local peer = others[from]
    if not peer or clock - peer.heard >= SILENT then
        peer = { presses = data.presses, orange = data.orange }
        others[from] = peer
    end
    if net.is_host() then
        if peer.presses ~= data.presses and (by == from or not isLit(ORANGE)) then
            by = from
            orange = (orange + 1) % 256
            lit[ORANGE] = clock
            world.trigger("60")
        end
    else
        at = data.at ~= net.self() and data.at or 0
        ready = { data.ready, at ~= 0 }
        if peer.presses ~= data.presses then
            lit[BLUE] = clock
            world.trigger("60")
        end
        if peer.orange ~= data.orange and data.by ~= net.self() then
            lit[ORANGE] = clock
            world.trigger("60")
        end
    end
    heard = clock
    peer.heard = clock
    peer.ready = data.ready
    peer.presses = data.presses
    peer.orange = data.orange
    if from == 1 and data.open then
        openGate()
    end
end)

on("map_start", scan)
on("load", function()
    scan()
    raise = { clock + FIELD_LASTS + 1, clock + FIELD_LASTS + 1 }
end)

local function meet()
    names, crew = {}, 0
    for _, peer in net.peers() do
        names[peer.id] = peer.name
        crew += 1
    end
    if net.is_host() then
        ready, at = { atButton, false }, 0
        for id, peer in others do
            if not names[id] or clock - peer.heard >= SILENT then
                others[id] = nil
            elseif peer.ready and (at == 0 or id < at) then
                ready[ORANGE], at = true, id
            end
        end
    end
end

on("tick", function(dt: number)
    clock += dt
    if clock < due then
        return
    end
    due = clock + 0.06
    ticks += 1

    local me = player.get()
    local pos = me and me.pos
    if not pos then
        return
    end
    local side = mine()
    local other = 3 - side
    atButton = vector.magnitude(pos - vector.create(OUTWARD[side] * 1024, 336, 768)) < 230
    for side = 1, 2 do
        local p = lamps[side] and lamps[side].pos
        local out = p ~= nil and math.abs(p.x) > 1020
        if out and not lampOut[side] then
            press(side)
        end
        lampOut[side] = out
    end

    meet()
    if linked() and net.is_host() and isLit(BLUE) and isLit(ORANGE) then
        openGate()
    end
    if net.state() ~= "none" then
        net.send(net.is_host() and "all" or "host", "here", {
            ready = atButton,
            presses = presses,
            open = gateOpen(),
            at = at,
            by = by,
            orange = orange,
        })
    end
    if linked() and not gateOpen() and not inWing(other, pos) then
        holdFields(other)
    end
    local s = ticks % 2 + 1
    setLight(s, gateOpen() or isLit(s) or (not linked() and alone[s]))
end)

local TOP = 0.2

local function say(x: number, y: number, text: string, colour: number)
    ui.text(x, y, text, { size = 0.022, color = colour })
end

local function line(row: number, side: number, whom: string, what: string)
    local y = TOP + 0.01 + row * 0.034
    ui.rect(0.02, y + 0.003, 0.013, 0.018, COLOUR[side])
    say(0.042, y, NAME[side], COLOUR[side])
    say(0.18, y, whom, WHITE)
    say(0.34, y, what, WHITE)
end

local function called(id: number): string
    return string.sub(names[id] or "partner", 1, 11)
end

local function who(side: number): string
    if side == mine() and (atButton or side == BLUE or (crew < 3 and at == 0)) then
        return "you"
    elseif side == BLUE then
        return called(1)
    elseif at ~= 0 then
        return called(at)
    elseif crew > 2 then
        return (crew - 1) .. " players"
    end
    return called((next(others)) or 0)
end

local function hint(side: number): string
    if not linked() then
        return "Alone: press one, then the other."
    elseif side == ORANGE and ready[ORANGE] and not atButton then
        return called(at) .. " is at the ORANGE button."
    elseif isLit(3 - side) then
        return "PRESS NOW!"
    elseif isLit(side) then
        return NAME[3 - side] .. " must press now!"
    elseif atButton then
        return ready[3 - side] and "Both in place. Press together!" or "Wait for " .. NAME[3 - side] .. "."
    end
    return "Go to the " .. NAME[side] .. " button."
end

on("ui_draw", function()
    if gateOpen() then
        return
    end
    local side = mine()
    ui.rect(0.01, TOP, 0.5, 0.117, 0x000000A0)
    for s = 1, 2 do
        if linked() then
            local there = ready[s] or s == side and atButton
            line(s - 1, s, who(s), isLit(s) and "PRESSED" or there and "at the button" or "on the way")
        else
            line(s - 1, s, "button", alone[s] and "pressed" or "not pressed")
        end
    end
    say(0.02, TOP + 0.08, hint(side), WHITE)
end)
