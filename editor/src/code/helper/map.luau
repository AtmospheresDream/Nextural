local QUARRY = 2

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
}

local WORDS = { dies = true, taken = true, used = true, entered = true, near = true, moves = true, returns = true }
local maps: { [string]: Map } = {}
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

Thing.start = Thing.open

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
                name = called, at = row.at, kind = row.kind, tag = row.tag,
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
            there(row.kind)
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

    maps[name] = {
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
