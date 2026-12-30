local QUARRY = 5

export type What = "dies" | "taken" | "used" | "entered" | "near" | "moves" | "returns"
export type Row = { kind: string, at: vector, tag: number?, sign: string? }
export type Thing = {
    name: string,
    at: vector,
    entity: Entity?,
    alive: boolean,
    moved: boolean,
    when: (self: Thing, what: What, run: () -> (), distance: number?) -> (),
    open: (self: Thing) -> boolean,
    start: (self: Thing) -> boolean,
}
export type Map = {
    thing: (name: string) -> Thing,
    on: (event: string, run: (...any) -> ...any) -> (),
    say: (words: string) -> (),
    rule: (event: {any}, test: {any}?, run: () -> (), ...any) -> (),
    take: (kind: string, amount: number) -> (),
    set_inventory: (kind: string, amount: number) -> (),
    control: (target: Thing, action: string) -> (),
    pickup: (kind: string, at: vector) -> (),
    trial: (run: () -> ()) -> (),
    trigger: (exit: string) -> boolean,
    wait: (seconds: number) -> number,
    message: (words: string) -> (),
    give: (kind: string) -> (),
    appear: (kind: string, count: number, at: vector) -> (),
    teleport: (at: vector) -> (),
    move: (target: Thing, at: vector) -> (),
    count: (counter: string, by: number) -> (),
}

local WORDS = { dies = true, taken = true, used = true, entered = true, near = true, moves = true, returns = true }
local maps: { [string]: Map } = {}
local network = false
local receive, resend = {}, {}
local early = 2
local later = {}

local Thing = {}
Thing.__index = Thing

function Thing.when(self, what: What, run: () -> (), distance: number?)
    if not WORDS[what] then
        error(`"{what}" is not one of dies, taken, used, entered, near, moves, returns`, 2)
    end
    if what == "used" and not self.sign then
        error(`"{self.name}" has no sign, so a script cannot see that it is used`, 2)
    end
    table.insert(self.watches, { what = what, run = run, distance = distance or 300, near = false })
end

function Thing.open(self): boolean
    if not self.tag then
        error(`"{self.name}" has no number, so a script cannot set it off`, 2)
    end
    if early > 0 then
        table.insert(later, self.tag)
        return true
    end
    return world.trigger(tostring(self.tag))
end

function Thing.start(self): boolean
    if self.send and self.tag then
        self.send("signal", tostring(self.tag))
    end
    return self:open()
end

local function by_place(thing, list): Entity?
    local best, least = nil, 160
    for _, one in list do
        local e, p = one.entity, one.at
        if p and math.abs(p.x - thing.at.x) < 8 and math.abs(p.z - thing.at.z) < 8 then
            local up = math.abs(p.y - thing.at.y)
            if up < least then
                best, least = e, up
            end
        end
    end
    return best
end

local function by_id(id, list): Entity?
    for _, one in list do
        if one.entity.id == id then
            return one.entity
        end
    end
    return nil
end

local function away(thing): boolean
    local p = thing.entity and thing.entity.pos
    return p ~= nil and vector.magnitude(p - thing.at) > 1
end

local function wrapped(words: string): { string }
    local out = {}
    for row in string.gmatch(words, "[^\r\n]+") do
        local line = ""
        for word in string.gmatch(row, "%S+") do
            word = string.sub(word, 1, 200)
            if line ~= "" and #line + #word > 35 then
                table.insert(out, line)
                line = word
            else
                line = if line == "" then word else line .. " " .. word
            end
        end
        table.insert(out, line)
    end
    return out
end

return function(name: string): Map
    if maps[name] then
        return maps[name]
    end
    local rows: { [string]: Row } = require("names/" .. name)
    local things = {}
    local order = {}
    local due = {}
    local first = {}
    local ids = {}
    local said = {}
    local here = false
    local running = false
    local replies, opening = {}, {}
    local untilReady = 0

    local pending = {}

    local function deliver(peer)
        local replay = pending[peer]
        while replay.steps[replay.at] do
            if not net.send(peer, "quarry_step", replay.steps[replay.at]) then
                if replay.at > 1 then
                    replay.steps = table.move(replay.steps, replay.at, #replay.steps, 1, {})
                    replay.at = 1
                end
                return
            end
            replay.at += 1
        end
        replies[peer] = game.time() + 1
        pending[peer] = nil
    end

    local function broadcast(what, value, at)
        if not running or not net.is_host() then
            return
        end
        local step = { map = name, what = what, value = value, at = at or vector.create(0, 0, 0) }
        local starting = game.time() < untilReady
        if starting and #opening < 48 then
            table.insert(opening, step)
        end
        if starting or next(pending) then
            for _, peer in net.peers() do
                local replay = pending[peer.id]
                if replay then
                    if #replay.steps < 48 then
                        table.insert(replay.steps, step)
                    else
                        log.warn("Could not share this step: ", what)
                    end
                elseif peer.id ~= 1 and (not starting or replies[peer.id]) and not net.send(peer.id, "quarry_step", step) then
                    pending[peer.id] = { steps = {step}, at = 1 }
                end
            end
        elseif #net.peers() > 1 and not net.send("all", "quarry_step", step) then
            log.warn("Could not share this step: ", what)
        end
    end

    local function there(kind: string)
        if not first[kind] then
            first[kind] = {}
            for _, e in world.find(kind) do
                table.insert(first[kind], { entity = e, at = e.pos })
            end
        end
        return first[kind]
    end

    local function seek(t)
        if t.kind == "lamp" then return end
        local list = there(t.kind)
        t.entity = if ids[t.name] then by_id(ids[t.name], list) else by_place(t, list)
        t.alive = t.entity ~= nil
        t.moved = t.alive and away(t)
        t.entered = false
        if t.entity then
            ids[t.name] = t.entity.id
        else
            log.info(`{name}: {t.name} ({t.kind}) is not on the map now`)
        end
    end

    local function thing(called: string)
        local row = rows[called]
        if not row then
            error(`map {name} has no thing called "{called}"`, 2)
        end
        if not things[called] then
            local t = setmetatable({
                name = called, send = broadcast, at = row.at, kind = row.kind, tag = row.tag,
                sign = row.sign and thing(row.sign), watches = {},
                alive = false, moved = false, entered = false,
            }, Thing)
            things[called] = t
            table.insert(order, t)
            if here then
                seek(t)
                store.set("things/" .. name, ids)
            end
        end
        return things[called]
    end

    on("map_start", function()
        here = world.map_info().local_name == name
        if not here then
            return
        end
        early = 2
        table.clear(later)
        table.clear(said)
        local key = "things/" .. name
        ids = game.time() > 0 and store.get(key) or {}
        table.clear(due)
        table.clear(first)
        for _, row in rows do
            if row.kind ~= "lamp" then there(row.kind) end
        end
        for _, t in order do
            seek(t)
        end
        for _, t in order do
            for _, w in t.watches do
                w.near = w.what == "used" and away(t.sign)
            end
        end
        store.set(key, ids)
    end)

    on("map_end", function()
        here = false
    end)

    on("zone_enter", function(zone, ent)
        if not here or ent.kind ~= "player" then
            return
        end
        for _, t in order do
            if t.entity == zone then
                t.entered = true
            end
        end
    end)

    on("tick", function()
        if not here then
            return
        end
        if early > 0 then
            early -= 1
            if early == 0 then
                for _, tag in later do
                    world.trigger(tostring(tag))
                end
            end
        end
        local me = player.get()
        local eye = me and me.pos
        for _, t in order do
            if t.entered then
                t.entered = false
                for _, w in t.watches do
                    if w.what == "entered" then
                        table.insert(due, w.run)
                    end
                end
            end
            if t.alive then
                local gone = not t.entity.alive
                local moved = not gone and away(t)
                for _, w in t.watches do
                    local hit = false
                    if w.what == "dies" or w.what == "taken" then
                        hit = gone
                    elseif w.what == "moves" then
                        hit = moved and not t.moved
                    elseif w.what == "returns" then
                        hit = not gone and t.moved and not moved
                    elseif w.what == "near" and eye and not gone then
                        local near = vector.magnitude(eye - t.entity.pos) < w.distance
                        hit = near and not w.near
                        w.near = near
                    elseif w.what == "used" and t.sign.alive then
                        local out = away(t.sign)
                        hit = out and not w.near
                        w.near = out
                    end
                    if hit then
                        table.insert(due, w.run)
                    end
                end
                t.alive, t.moved = not gone, moved
            end
        end
        while #due > 0 do
            table.remove(due, 1)()
        end
    end)

    on("ui_draw", function()
        while said[1] and (not here or said[1].ends < game.time()) do
            table.remove(said, 1)
        end
        for i, row in said do
            local y = 0.62 + i * 0.05
            ui.text(0.502, y + 0.003, row.words, { size = 0.036, align = "center", color = 0x000000C0 })
            ui.text(0.5, y, row.words, { size = 0.036, align = "center" })
        end
    end)

    local rules, ready, sleeping = {}, {}, {}
    local memory, started, active
    local saved = "rules/" .. name .. "/"
    local restore, request = false, 0
    local actions = { open=true, close=true, stop=true, lock=true, unlock=true, keep_open=true,
        hide=true, show=true, freeze=true, wake=true, light_on=true, light_off=true }

    local function share(what, value, at)
        if what == "say" then
            maps[name].say(value)
        elseif what == "give" then
            return player.give(value)
        elseif what == "take" then
            return player.take(value, at.x)
        elseif what == "set_inventory" then
            return player.set_inventory(value, at.x)
        elseif what == "pickup" then
            return world.pickup(value, at)
        elseif what == "light_on" or what == "light_off" then
            return light and rows[value] and light.set(rows[value].lamp or value, if what == "light_on" then 100 else 0)
        elseif actions[what] then
            local target = thing(value)
            if what == "freeze" or what == "wake" then
                if net.state() ~= "none" and not net.is_host() then
                    return true
                end
            end
            return target.entity and world.control(target.entity, what)
        elseif what == "teleport" then
            local me = player.get()
            return me and me:set_pos(at + vector.create(0, 80, 0))
        elseif what == "signal" then
            return world.trigger(value)
        end
        return true
    end

    local function together(what, value, at)
        if not share(what, value, at) then
            error("Could not " .. what .. " " .. value, 3)
        end
        broadcast(what, value, at)
    end

    local function save()
        for part, values in memory do
            local ok, why = store.set(saved .. part, values)
            if not ok then
                log.warn("Could not save rules for ", name, " ", why)
                break
            end
        end
    end

    local function passes(rule)
        local test = rule.test
        if not test then
            return true
        end
        local kind, value = test[1], test[2]
        if kind == "first" then
            local key = tostring(rule.id)
            if memory.ran[key] then
                return false
            end
            memory.ran[key] = true
            save()
            return true
        elseif kind == "key" then
            return player.inventory and (player.inventory(value) or 0) > 0
        elseif kind == "carrying" then
            return (player.inventory(value) or 0) >= test[3]
        elseif kind == "at_least" then
            return (memory.counts[value] or 0) >= test[3]
        elseif kind == "skill" then
            local _, skill = game.skill()
            return skill == value
        elseif kind == "players" then
            return math.max(1, #net.peers()) >= value
        end
        return false
    end

    local function resume(job)
        running = true
        local ok, seconds = coroutine.resume(job.thread)
        running = false
        if not ok then
            log.warn("Rule ", job.id, " failed: ", seconds)
        elseif coroutine.status(job.thread) == "suspended" then
            job.at = game.time() + seconds
            table.insert(sleeping, job)
        elseif job.rule and job.rule.parts[job.part + 1] then
            local at = game.time() + job.rule.parts[job.part + 1]
            local key = tostring(job.id) .. "/" .. tostring(job.part + 2)
            if #memory.waits < 128 then
                table.insert(memory.waits, key)
                table.insert(memory.due, at)
                save()
            else
                log.warn("Too many rules waiting on ", name)
            end
        end
    end

    local function play(rule, part)
        resume({ id = rule.id, rule = rule, part = part, thread = coroutine.create(rule.parts[part]) })
    end

    local function emit(rule)
        if active then
            table.insert(ready, rule)
        end
    end

    local function reset(loaded)
        table.clear(ready)
        table.clear(sleeping)
        for _, rule in rules do
            rule.completed = false
        end
        table.clear(pending)
        table.clear(replies)
        table.clear(opening)
        untilReady = game.time() + 5
        request = 0
        active = here and (net.state() == "none" or net.is_host())
        if here and not active then
            request = 18
        end
        if not active then
            return
        end
        memory = { counts = {}, ran = {}, timed = {}, waits = {}, due = {}, held = {}, lights = {} }
        restore = loaded
        if loaded then
            for part in memory do
                memory[part] = store.get(saved .. part) or {}
            end
        end
        save()
        started = false
    end

    local function advance()
        if request > 0 and here then
            request -= 1
            if request == 0 then
                if not net.send("host", "quarry_step", {map=name, what="ready", value="", at=vector.create(0,0,0)}) then
                    request = 1
                end
            end
        end
        if not active or early > 0 then
            return
        end
        for peer in pending do
            deliver(peer)
        end
        local now = game.time()
        if restore then
            restore = false
            for _, state in {memory.held, memory.lights} do
                for target, what in state do
                    if rows[target] and actions[what] and share(what, target) then
                        running = true
                        broadcast(what, target)
                        running = false
                    end
                end
            end
        end
        local pendingParts = {}
        for i = #memory.waits, 1, -1 do
            if not memory.due[i] or memory.due[i] <= now then
                table.insert(pendingParts, table.remove(memory.waits, i))
                table.remove(memory.due, i)
            end
        end
        if #pendingParts > 0 then
            save()
            for i = #pendingParts, 1, -1 do
                local id, part = string.match(pendingParts[i], "^(%d+)/(%d+)$")
                local rule = rules[tonumber(id)]
                if rule and rule.parts[tonumber(part)] then
                    play(rule, tonumber(part))
                end
            end
        end
        for _, rule in rules do
            local event = rule.event
            local key = tostring(rule.id)
            if event[1] == "start" and not started and not memory.timed[key]
                or event[1] == "after" and now >= event[2] and not memory.timed[key] then
                memory.timed[key] = true
                emit(rule)
                save()
            end
        end
        started = true
        local waiting = sleeping
        sleeping = {}
        for _, job in waiting do
            if job.at <= now then
                resume(job)
            else
                table.insert(sleeping, job)
            end
        end
        local pending = ready
        ready = {}
        for _, rule in pending do
            if passes(rule) then
                play(rule, 1)
            end
        end
    end

    local function listen()
        if not network then
            network = true
            net.define("quarry_step", { map = "str", what = "str", value = "str", at = "vec3" }, { reliable = true })
            net.on("quarry_step", function(from, data)
                if from == 1 and not net.is_host() and receive[data.map] then
                    receive[data.map](data)
                elseif net.is_host() and data.what == "ready" and resend[data.map] then
                    resend[data.map](from)
                end
            end)
        end
        resend[name] = function(peer)
            if not active or not here or pending[peer] or (replies[peer] or -1) > game.time() then
                return
            end
            local steps = {}
            if not replies[peer] and game.time() < untilReady then
                steps = table.clone(opening)
            else
                for _, state in {memory.held, memory.lights} do
                    for target, what in state do
                        table.insert(steps, {map=name, what=what, value=target, at=vector.create(0,0,0)})
                    end
                end
            end
            pending[peer] = { steps = steps, at = 1 }
            deliver(peer)
        end
        on("net_leave", function(peer)
            pending[peer], replies[peer] = nil, nil
        end)
        receive[name] = function(data)
            if here then
                table.insert(due, function()
                    if not share(data.what, data.value, data.at) then
                        log.warn("Could not ", data.what, " ", data.value)
                    end
                end)
            end
        end
        on("map_start", function(_, loaded)
            reset(loaded)
        end)
        on("map_end", function()
            active = false
        end)
        on("tick", advance)
        on("pickup_taken", function(_, kind, at)
            if not active then
                return
            end
            for _, rule in rules do
                local event = rule.event
                if event[1] == "taken" and event[2].kind == kind then
                    local d = event[2].at - at
                    if math.abs(d.x) < 8 and math.abs(d.z) < 8 and math.abs(d.y) < 160 then
                        emit(rule)
                    end
                end
            end
        end)
        on("death", function(ent)
            if not active then
                return
            end
            for _, rule in rules do
                local event = rule.event
                if event[1] == "dies" or event[1] == "all_dead" then
                    local hit, all = false, true
                    for i = 2, #event do
                        local target = event[i].entity
                        if target and target.id == ent.id then
                            hit = true
                        elseif target and target.alive then
                            all = false
                        end
                    end
                    if hit and all and (event[1] == "dies" or not rule.completed) then
                        rule.completed = true
                        emit(rule)
                    end
                end
            end
        end)
    end

    maps[name] = {
        trial = function(run)
            if not active then
                error("Start this map with a rule switched on before trying it.", 2)
            end
            emit({ id = "trial", parts = {run} })
        end,
        rule = function(event, test, run, ...)
            if #rules == 0 then
                listen()
            end
            local rule = { id = #rules + 1, event = event, test = test, parts = {run, ...} }
            for i = 2, #rule.parts, 2 do
                local seconds = rule.parts[i]
                if type(seconds) ~= "number" or not (seconds > 0 and seconds <= 1000000)
                    or type(rule.parts[i + 1]) ~= "function" then
                    error("Each wait needs a time and a following step.", 2)
                end
            end
            table.insert(rules, rule)
            local what = event[1]
            if what == "used" or what == "entered" or what == "moves" or what == "near" or what == "returns" then
                event[2]:when(what, function()
                    emit(rule)
                end, event[3])
            end
        end,
        trigger = function(exit)
            return world.trigger(exit)
        end,
        wait = function(seconds)
            if running then
                coroutine.yield(seconds)
            end
            return seconds
        end,
        count = function(counter, by)
            local before = memory.counts[counter] or 0
            memory.counts[counter] = before + by
            save()
            for _, rule in rules do
                local event = rule.event
                if event[1] == "reaches" and event[2] == counter and before < event[3] and before + by >= event[3] then
                    emit(rule)
                end
            end
        end,
        message = function(words)
            together("say", words)
        end,
        give = function(kind)
            together("give", kind)
        end,
        take = function(kind, amount)
            together("take", kind, vector.create(amount, 0, 0))
        end,
        set_inventory = function(kind, amount)
            together("set_inventory", kind, vector.create(amount, 0, 0))
        end,
        pickup = function(kind, at)
            together("pickup", kind, at)
        end,
        control = function(target, what)
            if not actions[what] then
                error("Choose an action for " .. target.name, 2)
            end
            together(what, target.name)
            if what == "light_on" or what == "light_off" then
                memory.lights[target.name] = what
            else
                memory.held[target.name] = if what == "unlock" or what == "wake" or what == "show"
                    or what == "open" or what == "close" then nil else what
            end
            save()
        end,
        teleport = function(at)
            together("teleport", "", at)
        end,
        move = function(target, at)
            if not target.entity or not target.entity:set_pos(at) then
                error("Cannot move " .. target.name, 2)
            end
        end,
        appear = function(kind, count, at)
            for i = 1, count do
                local x = ((i - 1) % 3) * 160
                local z = math.floor((i - 1) / 3) * 160
                if not world.spawn(kind, at + vector.create(x, 0, z)) then
                    error("Cannot make " .. kind .. " appear here", 2)
                end
            end
        end,
        thing = thing,
        say = function(words)
            words = tostring(words)
            local ends = game.time() + 3 + #words / 14
            for _, line in wrapped(words) do
                table.insert(said, { words = line, ends = ends })
            end
            while #said > 6 do
                table.remove(said, 1)
            end
        end,
        on = function(event, run)
            on(event, function(...)
                if here then
                    return run(...)
                end
                return nil
            end)
        end,
    }
    return maps[name]
end
