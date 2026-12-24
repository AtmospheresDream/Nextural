local sync = require("zt/sync")
local GOAL = 12
local PAUSE = 15
local CROWD = 8
local STILL = 20
local SUPPLY = { "gun_pistol", "gun_shotgun", "gun_subgun", "item_chocbar", "ammo_shell", "ammo_mach" }
local wave = 0
local brutes = 0
local wait = PAUSE
local phase = "ready"
local kept = store.get("best")
local best = if type(kept) == "number" then kept else 0
local supplied = 0
local elapsed = 0
local due = 0
local living: { { ent: Entity, pos: vector, still: number } } = {}
local shown = 0
local trail: { vector } = {}

net.define("wave_started", { wave = "u32" }, { reliable = true })

net.on("wave_started", function(from, data)
    if from == 1 and not net.is_host() then
        wave = data.wave
    end
end)

local function announce(to: number | "all")
    if not net.send(to, "wave_started", { wave = wave }) then
        log.warn("Wave announcement could not be sent")
    end
end

local function enter(next: string)
    phase = next
    shown = 0
    if (phase == "won" or phase == "over") and wave > best then
        best = wave
        store.set("best", best)
    end
end

sync.on_var("brutes", function(value)
    if type(value) == "number" and not net.is_host() then
        brutes = value
    end
end)
sync.on_var("wait", function(value)
    if type(value) == "number" and not net.is_host() then
        wait = value
    end
end)
sync.on_var("phase", function(value)
    if type(value) == "string" and not net.is_host() then
        enter(value)
    end
end)

local function share()
    for i = #living, 1, -1 do
        if not living[i].ent.alive then
            table.remove(living, i)
        end
    end
    brutes = #living + due
    wait = math.ceil(PAUSE - elapsed)
    sync.var("brutes", brutes)
    sync.var("wait", wait)
    sync.var("phase", phase)
end

local function reset()
    wave = 0
    elapsed = 0
    due = 0
    phase = "ready"
    table.clear(living)
    table.clear(trail)
end

on("net_session_start", reset)
on("net_session_end", reset)
on("map_start", function()
    supplied = 0
    if net.is_host() then
        reset()
        share()
        announce("all")
    end
end)

on("net_join", function(peer)
    if net.is_host() then
        announce(peer)
    end
end)

local function remember(pos: vector)
    if #trail == 0 or vector.magnitude(pos - trail[#trail]) >= 150 then
        table.insert(trail, pos)
        if #trail > 24 then
            table.remove(trail, 1)
        end
    end
end

local function open_spot(from: vector): vector
    local far = {}
    for _, spot in trail do
        local d = vector.magnitude(spot - from)
        if d >= 300 and d <= 1500 then
            table.insert(far, spot)
        end
    end
    if #far > 0 then
        return far[math.random(#far)]
    end
    local turn = math.random() * math.pi * 2
    return from + vector.create(math.cos(turn), 0, math.sin(turn)) * 96
end

local function fetch_lost(dt: number, to: vector)
    for _, brute in living do
        local pos = brute.ent.pos
        if pos and vector.magnitude(pos - brute.pos) > 32 then
            brute.pos = pos
            brute.still = 0
        elseif pos then
            brute.still += dt
            if brute.still >= STILL then
                brute.still = 0
                brute.ent:set_pos(open_spot(to))
            end
        end
    end
end

local function supply(alive: boolean): boolean
    supplied = math.clamp(supplied, math.max(wave - #SUPPLY, 0), wave)
    if supplied == wave or not alive then
        return false
    end
    player.give(SUPPLY[supplied % #SUPPLY + 1])
    supplied += 1
    return true
end

local function next_wave()
    due = math.min(1 + wave // 3, 4, CROWD - #living)
    if due > 0 then
        wave += 1
        announce("all")
    end
end

on("tick", function(dt: number)
    if net.state() ~= "hosting" and net.state() ~= "joined" then
        return
    end
    shown += dt
    local me = player.get()
    local pos = me and me.pos
    if not pos then
        return
    end
    local alive = (me.hp or 0) > 0
    if supply(alive) or not net.is_host() then
        return
    end
    remember(pos)
    if phase == "ready" and #trail > 1 then
        enter("waves")
    elseif phase == "waves" and not alive then
        enter("over")
    elseif phase == "waves" then
        elapsed += dt
        fetch_lost(dt, pos)
        if due > 0 then
            due -= 1
            local spot = open_spot(pos)
            local brute = world.spawn("xBrute", spot, nil)
            if brute then
                table.insert(living, { ent = brute, pos = spot, still = 0 })
            end
        elseif wave == GOAL then
            elapsed = 0
            if brutes == 0 then
                enter("won")
            end
        elseif elapsed >= PAUSE then
            elapsed = 0
            next_wave()
        end
    end
    share()
end)

local function status(): string
    local left = if brutes == 1 then "1 brute left" else brutes .. " brutes left"
    if phase == "ready" then
        return if net.is_host() then "Walk on to start the waves" else "The waves start when the host walks on"
    elseif phase == "won" then
        return "You won. A new run starts on the next map"
    elseif phase ~= "waves" then
        return "Best so far: wave " .. best
    elseif wave == GOAL then
        return left .. ". This is the last wave"
    end
    return left .. ". Next wave in " .. wait
end

on("ui_draw", function()
    local state = net.state()
    if state ~= "joined" and state ~= "hosting" then
        return
    end
    ui.text(0.03, 0.17, "Wave " .. wave .. " of " .. GOAL)
    ui.text(0.03, 0.205, status(), { size = 0.022 })
    local me = player.get()
    local down = me ~= nil and (me.hp or 0) <= 0
    if phase == "won" and shown < 10 then
        ui.text(0.5, 0.42, "You survived all " .. GOAL .. " waves", { size = 0.05, align = "center" })
    elseif phase == "over" then
        ui.text(0.5, 0.42, "You reached wave " .. wave .. " of " .. GOAL, { size = 0.05, align = "center" })
    end
    if down then
        local what = if net.is_host() then "start the waves again" else "come back"
        ui.text(0.5, 0.49, "Press fire to " .. what, { align = "center" })
    elseif phase == "over" and not net.is_host() then
        ui.text(0.5, 0.49, "The waves start again when the host presses fire", { align = "center" })
    end
end)
