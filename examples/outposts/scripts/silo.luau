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
local partner = { heard = -100 }

net.define("here", { ready = "bool", presses = "u8", open = "bool" }, { reliable = false })

local function linked(): boolean
    return clock - partner.heard < SILENT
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
    elseif side == mine() then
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
    if from ~= partner.id then
        if linked() then
            return
        end
        partner = { id = from, name = "partner", heard = clock }
        for _, peer in net.peers() do
            if peer.id == from then
                partner.name = peer.name
            end
        end
    end
    if partner.presses and partner.presses ~= data.presses then
        lit[3 - mine()] = clock
        world.trigger("60")
    end
    partner.heard = clock
    partner.ready = data.ready
    partner.presses = data.presses
    if from == 1 and data.open then
        openGate()
    end
end)

on("map_start", scan)
on("load", function()
    scan()
    raise = { clock + FIELD_LASTS + 1, clock + FIELD_LASTS + 1 }
end)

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
    for side = 1, 2 do
        local p = lamps[side] and lamps[side].pos
        local out = p ~= nil and math.abs(p.x) > 1020
        if out and not lampOut[side] then
            press(side)
        end
        lampOut[side] = out
    end

    local side = mine()
    local other = 3 - side
    atButton = vector.magnitude(pos - vector.create(OUTWARD[side] * 1024, 336, 768)) < 230
    if linked() and net.is_host() and isLit(BLUE) and isLit(ORANGE) then
        openGate()
    end
    if net.state() ~= "none" then
        net.send(net.is_host() and "all" or "host", "here", { ready = atButton, presses = presses, open = gateOpen() })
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

local function line(row: number, side: number, who: string, what: string)
    local y = TOP + 0.01 + row * 0.034
    ui.rect(0.02, y + 0.003, 0.013, 0.018, COLOUR[side])
    say(0.042, y, NAME[side], COLOUR[side])
    say(0.18, y, string.sub(who, 1, 11), WHITE)
    say(0.34, y, what, WHITE)
end

local function hint(side: number): string
    if not linked() then
        return "Alone: press one, then the other."
    elseif isLit(3 - side) then
        return "PRESS NOW!"
    elseif isLit(side) then
        return "Your partner must press now!"
    elseif atButton then
        return partner.ready and "Both in place. Press together!" or "Wait for your partner."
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
            local ready = s == side and atButton or s ~= side and partner.ready
            line(s - 1, s, s == side and "you" or partner.name, isLit(s) and "PRESSED" or ready and "at the button" or "on the way")
        else
            line(s - 1, s, "button", alone[s] and "pressed" or "not pressed")
        end
    end
    say(0.02, TOP + 0.08, hint(side), WHITE)
end)
