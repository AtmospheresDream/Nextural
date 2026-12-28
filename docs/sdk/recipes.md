# Recipes

Each recipe is a small mod you can play and change. Copy its folder from [examples/recipes](../../examples/recipes) into the game's `mods` folder. Under **MODS**, select the mod and click **Enable**. Restart the game. You can try two together, such as Clock and Kill Counter.

For a recipe that needs [Practice Yard](#practice-yard), copy and enable `practice` too. After restarting, choose **MODS → Campaigns → Practice Yard → New**. In your own map, [Quarry](editor.md) shows the coordinates of a chosen thing at **Place**, as across, deep and up. A script wants them as across, up and deep. In the running game, [Show where you stand](#show-where-you-stand) shows yours.

Most scripts use the same five lines in `mod.txt`. Here they are for Clock. For another script, put its folder name after `id =` and its menu name after `title =`. Recipes that need the yard have one more line, `requires = practice`. Where the file holds anything else, the recipe shows it in full.

`mods/clock/mod.txt`

```ini
format = 1
id = clock
title = Clock
version = 1.0.0
script = scripts/main.luau
```

The download includes the built maps. To change one, open the `mod.txt` of its mod in [Quarry](editor.md) and press F9, which builds the map and plays it.

Without Quarry, and in a checkout, build the map beside its plan. From the download folder, replace `/path/to/Zortch` with the game folder and run this for Practice Yard.

```sh
bin/nxmap build "/path/to/Zortch/mods/practice/maps/map_yard/plan.txt" "/path/to/Zortch/mods/practice/maps/map_yard"
```

For another map, change both paths. In a checkout, run `make nxmap` once and use `build/tools/nxmap` in place of `bin/nxmap`. Restart after each edit and start a new game, because the game [refuses saves](scripting.md#a-loaded-save-starts-the-map-again) that were made before the edit.

Most recipes keep nothing in a save. When you load one, `map_start` runs again, so Kill Counter is back at 0. The recipes under [Time and memory](#time-and-memory) say what they keep.

| Part | Recipes |
| --- | --- |
| First scripts | [Clock](#clock), [Show where you stand](#show-where-you-stand), [List things](#list-things), [Name what you look at](#name-what-you-look-at), [Low health](#low-health), [Regeneration](#regeneration), [Map title](#map-title), [Monster radar](#monster-radar), [Story page](#story-page), [Choice page](#choice-page) |
| Monsters | [Kill counter](#kill-counter), [Health for a kill](#health-for-a-kill), [Brutes burst](#brutes-burst), [Last monsters](#last-monsters), [Boss bar](#boss-bar), [Waves](#waves), [Ambush](#ambush) |
| Hits and keys | [Show pressed keys](#show-pressed-keys), [Shot counter](#shot-counter), [Damage numbers](#damage-numbers), [Only head shots count](#only-head-shots-count), [One second chance](#one-second-chance), [Dash](#dash) |
| Places and doors | [Message at the door](#message-at-the-door), [Jump pad](#jump-pad), [Empty room door](#empty-room-door), [Three switches](#three-switches), [Collect to open](#collect-to-open), [Key door](#key-door), [Lift](#lift), [Teleport pads](#teleport-pads), [Secret room](#secret-room), [Back from the pit](#back-from-the-pit), [Breakable wall](#breakable-wall) |
| Time and memory | [Gift once](#gift-once), [Checkpoint](#checkpoint), [Race](#race), [Countdown](#countdown), [Secret counter](#secret-counter), [Death counter](#death-counter) |
| Sound and pictures | [Sound at the arch](#sound-at-the-arch), [Music change](#music-change), [Own sky](#own-sky), [New texture](#new-texture), [New sound](#new-sound), [Wall sign](#wall-sign) |
| Numbers and difficulty | [Weak brutes](#weak-brutes), [High jump](#high-jump), [Moon](#moon), [Quick pistol](#quick-pistol), [Difficulty](#difficulty) |
| Campaigns | [Two maps](#two-maps), [Next map](#next-map) |
| Together | [Shared score](#shared-score), [Kills of each player](#kills-of-each-player), [Two on a lever](#two-on-a-lever), [A gift from the host](#a-gift-from-the-host), [Call for help](#call-for-help) |
| The practice map | [Practice Yard](#practice-yard) |

## First scripts

### Clock

Show the map clock in minutes and seconds on any map.

`mods/clock/scripts/main.luau`

```luau
local size = 0.04

on("ui_draw", function()
    local elapsed = math.floor(game.time())
    local minutes = math.floor(elapsed / 60)
    local seconds = elapsed % 60
    local time = string.format("%d:%02d", minutes, seconds)
    ui.text(0.5, 0.04, time, { size = size, align = "center" })
end)
```

**You see** a clock at the top centre of the screen. It goes from `0:59` to `1:00`.

**Change** `local size = 0.04` to `local size = 0.08` to double the height of the digits.

### Show where you stand

Read off the coordinates and angle for a start in your own plan.

`mods/where_am_i/scripts/main.luau`

```luau
local left = 0.04
local middle = 80

local function line(y, text, number)
    ui.text(left, y, string.format(text, math.round(number)))
end

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then
        return
    end
    line(0.22, "x %d", visitor.pos.x)
    line(0.27, "y %d", visitor.pos.y - middle)
    line(0.32, "z %d", visitor.pos.z)
    line(0.37, "%d degrees", visitor.ori.x)
end)
```

**You see** four numbers on the left. Stand still at the start of [Practice Yard](#practice-yard) and look straight ahead for `x 0`, `y 0`, `z 640` and `0 degrees`.

The game measures from the middle of your body, so the script takes 80 off `pos.y` to show the floor height when you stand.

**Change** `local middle = 80` to `local middle = 0` to read the height to use with `set_pos`.

### List things

Find the names to use in your scripts by counting each kind of thing on a map.

`mods/list_things/scripts/main.luau`

```luau
on("map_start", function(map)
    local counts = {}
    local names = {}
    for _, thing in world.find("*") do
        local name = thing.kind
        if not counts[name] then
            table.insert(names, name)
            counts[name] = 0
        end
        counts[name] += 1
    end

    log.info(map)
    table.sort(names)
    for _, name in names do
        log.info(name, counts[name])
    end
end)
```

**You see** nothing new on screen. Open `mods/list_things/log.txt` after starting a map to find the names in alphabetical order, each with its count.

The search stops at 256 things, including doors and pickups.

**Change** `world.find("*")` to `world.find("ammo_shell")` to count just the boxes of shells.

### Name what you look at

Find the name to use in a script by aiming at a thing on any map.

`mods/look_name/scripts/main.luau`

```luau
local range = 8192

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    local eye, direction = player.view()
    if not eye or not direction then return end
    local _, _, thing = world.raycast(eye, eye + direction * range, visitor)
    if not thing then return end
    local name = thing.kind
    local health = thing.hp
    if health then
        name ..= "  " .. math.ceil(health) .. " HP"
    end
    ui.text(0.96, 0.77, name, { align = "right" })
end)
```

**You see** the name on the right, with health beside it if the thing has any. In [Practice Yard](#practice-yard), aim down at a box of shells for `ammo_shell`, then at a bare wall to clear the line.

An invisible trigger can get in the way.

**Change** `local range = 8192` to `local range = 300` to name only things close to you.

### Low health

Warn the player when his health drops below 50.

`mods/low_health/scripts/main.luau`

```luau
local warning = 50
local edge = 0.02
local red = 0xED231BCC

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive or visitor.hp >= warning then
        return
    end
    ui.rect(0, 0, 1, edge, red)
    ui.rect(0, 1 - edge, 1, edge, red)
    ui.rect(0, edge, edge, 1 - 2 * edge, red)
    ui.rect(1 - edge, edge, edge, 1 - 2 * edge, red)
end)
```

**You see** a red border on all four sides of the screen. It goes away when your health reaches 50 again.

**Change** `local warning = 50` to `local warning = 100` for an earlier warning.

### Regeneration

Give the player 5 health each second until he has 100.

`mods/regeneration/scripts/main.luau`

```luau
local limit = 100
local gain = 5
local nextHeal = 0

on("map_start", function()
    nextHeal = game.time() + 1
end)

on("tick", function()
    if game.time() < nextHeal then
        return
    end
    nextHeal += 1
    local visitor = player.get()
    if visitor and visitor.alive and visitor.hp < limit then
        visitor:set_hp(math.min(limit, visitor.hp + gain))
    end
end)
```

**You see** your health climb at the bottom left after a fight. If you have 97 left, the next increase takes you to 100.

**Change** `local limit = 100` to `local limit = 200` to recover all your starting health.

### Map title

Show the short name of the map as you arrive.

`mods/map_title/scripts/main.luau`

```luau
local seconds = 5
local size = 0.075
local title = ""
local start = 0

on("map_start", function()
    local map = world.map_info()
    title = map.local_name or map.name
    start = game.time()
end)

on("ui_draw", function()
    local elapsed = game.time() - start
    if elapsed >= seconds then
        return
    end
    local fade = math.min(elapsed, 1, seconds - elapsed)
    local white = 0xFFFFFF00 + math.round(255 * fade)
    ui.text(0.5, 0.845, title, { size = size, color = white, align = "center" })
end)
```

**You see** the name fade in near the bottom of the screen and fade out again. In Practice Yard it reads `yard`, without the `practice__` at the front.

**Change** `local seconds = 5` to `local seconds = 8` to keep the name in view for three seconds longer.

### Monster radar

Plot living monsters within 1,500 units on a small radar.

`mods/monster_radar/scripts/main.luau`

```luau
local range = 1500
local aspect = 16 / 9
local monsters = {}
local nextSearch = 0

local function dot(x, y, colour)
    ui.rect(0.89 + x - 0.004, 0.5 + (y - 0.004) * aspect, 0.008, 0.008 * aspect, colour)
end

on("map_start", function() nextSearch = 0 end)

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    if game.time() >= nextSearch then
        nextSearch = game.time() + 1
        table.clear(monsters)
        for _, thing in world.find("*") do
            if string.match(thing.kind, "^beast_") then table.insert(monsters, thing) end
        end
    end
    local angle = math.rad(visitor.ori.x)
    local position = visitor.pos
    ui.rect(0.82, 0.5 - 0.07 * aspect, 0.14, 0.14 * aspect, 0x101921CF)
    dot(0, 0, 0xFFFFFFFF)
    for _, monster in monsters do
        if not monster.alive then continue end
        local offset = monster.pos - position
        if vector.magnitude(offset) > range then continue end
        local right = offset.x * math.cos(angle) - offset.z * math.sin(angle)
        local down = offset.x * math.sin(angle) + offset.z * math.cos(angle)
        dot(right * 0.065 / range, down * 0.065 / range, 0xFF3535FF)
    end
end)
```

**You see** a white dot for yourself in the middle of a square on the right. Face a monster and its red dot sits above yours, even through a wall.

The search runs once a second and can miss monsters on maps with more than 256 things.

**Change** `local aspect = 16 / 9` to `local aspect = 4 / 3` to keep the radar square in a 4:3 window.

### Story page

Show a note at the start of each map until you walk away or eight seconds pass.

`mods/story_page/scripts/main.luau`

```luau
local story = assert(assets.read_text("ui/story.txt"))
local start = nil

on("map_start", function()
    local visitor = player.get()
    start = visitor and visitor.pos
end)

on("load", function()
    start = nil
end)

on("tick", function()
    if not start then
        return
    end
    local visitor = player.get()
    if game.time() >= 8 or (visitor and vector.magnitude(visitor.pos - start) > 128) then
        start = nil
    end
end)

on("ui_draw", function()
    if not start then
        return
    end
    ui.rect(0.2, 0.2, 0.6, 0.48, 0x101921EF)
    ui.image("ui/badge.png", 0.44, 0.24, 0.12, 0.2)
    local height = 0.48
    for line in string.gmatch(story, "[^\r\n]+") do
        ui.text(0.5, height, line, { size = 0.035, align = "center" })
        height += 0.07
    end
end)
```

`mods/story_page/ui/story.txt`

```text
The watchman left at dawn.
His eye is still here.
```

`mods/story_page/ui/badge.png`

[![A gold eye on a shield](../../examples/recipes/story_page/ui/badge.png)](../../examples/recipes/story_page/ui/badge.png)

**You see** a gold eye above two lines of text. The note stays gone when you walk back or load a save.

**Change** the second line of `story.txt` to `He took the keys.` to give the note a different ending.

### Choice page

Let the player choose a weapon at the start of each map.

`mods/choice_page/scripts/main.luau`

```luau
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
```

**You see** two choices near the bottom of the screen. Look left for a submachine gun or right for a launcher and hold the view for two seconds while the gold bar fills.

Walk away to close the page without taking a weapon.

**Change** `local seconds = 2` to `local seconds = 1` to fill the bar in half the time.

## Monsters

### Kill counter

Count the monsters that die on each map.

`mods/kill_counter/scripts/main.luau`

```luau
local kills = 0

on("map_start", function() kills = 0 end)

on("death", function(thing)
    if string.match(thing.kind, "^beast_") then kills += 1 end
end)

on("ui_draw", function()
    ui.text(0.04, 0.1, "Kills: " .. kills)
end)
```

**You see** `Kills: 0` near the top left. The count goes up even when somebody else kills a monster.

A monster that gets up and dies again counts twice. The game's first level starts at 1, because something falls on a brute right away.

**Change** `"^beast_"` to `"^beast_brute$"` to count only ordinary brutes. In the yard the two on the sides count and the one in the middle does not.

### Health for a kill

Give the player 10 health for each monster he kills himself.

`mods/kill_reward/scripts/main.luau`

```luau
local reward = 10
local limit = 200

on("death", function(thing, killer)
    if not string.match(thing.kind, "^beast_") then return end
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    if killer ~= visitor then return end
    if visitor.hp < limit then
        visitor:set_hp(math.min(limit, visitor.hp + reward))
    end
end)
```

**You see** your health go up at the bottom left when you finish off a monster. A kill at 195 takes you to 200.

Only the host can set health in co-op.

**Change** `local reward = 10` to `local reward = 25` to get more health from each kill.

### Brutes burst

Make a dying brute hurt everything within 300 units, including you.

`mods/chain_blast/scripts/main.luau`

```luau
local radius = 300
local damage = 60

on("death", function(brute, killer)
    if brute.kind ~= "beast_brute" then return end
    local centre = brute.pos
    local visitor = player.get()
    if visitor and visitor.alive and vector.magnitude(visitor.pos - centre) <= radius then
        visitor:hurt(damage, killer)
    end
    for _, thing in world.find("*") do
        if thing == visitor or not thing.alive or not thing.hp then continue end
        if vector.magnitude(thing.pos - centre) <= radius then
            thing:hurt(damage, killer)
        end
    end
end)
```

**You see** your health drop if you stand beside an ordinary brute as he dies. Bring two wounded brutes together and the death of one can set off the other.

The burst reaches through walls. On a crowded map the search stops at 256 things and the game takes at most 64 hits from this script per step.

**Change** `local radius = 300` to `local radius = 700` to reach the minibrute from either brute's starting spot in [Practice Yard](#practice-yard).

### Last monsters

Point out the nearest monster when three or fewer are left.

`mods/last_monsters/scripts/main.luau`

```luau
local limit = 3
local directions = { "ahead", "right", "behind", "left" }
local monsters = {}
local nextSearch = 0

on("map_start", function() nextSearch = 0 end)

on("ui_draw", function()
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    if game.time() >= nextSearch then
        nextSearch = game.time() + 1
        table.clear(monsters)
        local things = world.find("*")
        if #things == 256 then return end
        for _, thing in things do
            if string.match(thing.kind, "^beast_") then table.insert(monsters, thing) end
        end
    end
    if #monsters > limit then return end
    local nearest = nil
    local distance = math.huge
    for _, monster in monsters do
        if not monster.alive then continue end
        local offset = monster.pos - visitor.pos
        if vector.magnitude(offset) < distance then
            nearest = offset
            distance = vector.magnitude(offset)
        end
    end
    if not nearest then return end
    local angle = math.deg(math.atan2(nearest.x, -nearest.z)) + visitor.ori.x
    local direction = directions[math.round(angle / 90) % 4 + 1]
    ui.text(0.04, 0.5, "Nearest: " .. math.round(distance) .. " " .. direction)
end)
```

**You see** the distance in map units on the left, with `ahead`, `right`, `behind` or `left` beside it. Turn on the spot to see the word change.

If the search reaches its limit of 256 things, the script hides the line because it cannot tell how many monsters are left.

**Change** `local limit = 3` to `local limit = 1` to get directions only to the last monster.

### Boss bar

Give the monster in the middle of [Practice Yard](#practice-yard) a name and a health bar.

`mods/boss_bar/scripts/main.luau`

```luau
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
```

**You see** `The Warden` above a red bar when you come within 1,800 units. It shrinks with each hit and stays in sight until he dies, even if you back away.

The script follows the first `beast_minibrute` on the map, so a difficulty that replaces him can leave you without a bar.

**Change** `local name = "The Warden"` to `local name = "Big Jim"` to rename him.

### Waves

Send one brute, then two, then three when the player steps on the plate in [Practice Yard](#practice-yard).

`mods/waves/scripts/main.luau`

```luau
local places = { 0, -768, 768 }
local gift = "armor_high"
local wave = nil
local brutes = {}

on("map_start", function()
    wave = nil
    table.clear(brutes)
end)

on("zone_enter", function(zone, visitor)
    if world.map_name() ~= "practice__yard" or wave ~= nil then return end
    if zone.kind ~= "xTrigMulti" or visitor.kind ~= "player" then return end
    wave = 0
end)

on("tick", function()
    if wave == nil or wave > #places then return end
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    for _, brute in brutes do
        if brute.alive then return end
    end
    wave += 1
    if wave > #places then
        ui.message("Well done!")
        player.give(gift)
        return
    end
    ui.message("Wave " .. wave)
    for index = 1, wave do
        local place = vector.create(places[index], 80, -1664)
        brutes[index] = world.spawn("beast_brute", place)
    end
end)
```

**You see** `Wave 1` and one new brute beyond the pillars. Each wave starts when the last brute falls, and clearing the third earns you `Well done!` and a suit of armour.

The three monsters already in the yard have no part in the count.

**Change** `local gift = "armor_high"` to `local gift = "gun_launcher"` to win a launcher instead.

### Ambush

Spring a trap when the player takes the shotgun in [Practice Yard](#practice-yard).

`mods/ambush/scripts/main.luau`

```luau
local distance = 352
local shotgun = nil
local touched = false

on("map_start", function(map)
    touched = false
    shotgun = nil
    if map == "practice__yard" then
        shotgun = world.find("gun_shotgun")[1]
    end
end)

on("pickup", function(visitor, item)
    if item == shotgun then
        touched = true
    end
end)

on("tick", function()
    if touched and not shotgun.alive then
        touched = false
        world.spawn("beast_brute", vector.create(-distance, 80, -448))
        world.spawn("beast_brute", vector.create(distance, 80, -448))
    end
end)
```

**You see** two extra brutes just beyond the first door, one on either side. If you cannot take the gun, the trap waits.

The game cannot put a monster into the map during `pickup`, so the script waits for the next step and checks that the gun has gone.

**Change** `local distance = 352` to `local distance = 192` to bring both brutes closer to the doorway.

## Hits and keys

### Show pressed keys

Show which controls you hold down while you film a game.

`mods/show_keys/scripts/main.luau`

```luau
local size = 0.025
local held = {}

on("map_start", function()
    table.clear(held)
end)

on("input", function(action, down)
    held[action] = down
end)

on("ui_draw", function()
    local actions = {}
    for action, down in held do
        if down then
            table.insert(actions, action)
        end
    end
    table.sort(actions)
    ui.text(0.04, 0.79, table.concat(actions, "  "), { size = size })
end)
```

**You see** `fire  forward` near the bottom left while you shoot and walk forwards. Let go of Fire and only `forward` stays.

If you use a toggle for Run or Crouch, its name stays until you press again.

**Change** `local size = 0.025` to `local size = 0.05` to double the height of the letters.

### Shot counter

Count shots and the things they fire, including misses. See [how shots work](runs.md).

`mods/shot_counter/scripts/main.luau`

```luau
local shots, rounds = 0, 0

on("map_start", function()
    shots, rounds = 0, 0
end)

on("shot", function(_, info)
    shots += 1
    rounds += info.count
end)

on("ui_draw", function()
    ui.text(0.02, 0.12, string.format("Shots %d   Projectiles %d", shots, rounds))
end)
```

**You see** one more shot and 26 more projectiles when you fire both barrels of a stock shotgun into a wall.

**Change** the handler to return early for `info.weapon ~= "gun_shotgun"` to count only shotgun blasts.

### Damage numbers

Show how hard each hit lands on a monster.

`mods/damage_numbers/scripts/main.luau`

```luau
local seconds = 1
local rise = 0.15
local hits = {}
local numbers = {}

on("map_start", function()
    table.clear(hits)
    table.clear(numbers)
end)

on("tick", function() table.clear(hits) end)

on("damage", function(monster, info)
    if monster.awake == nil or not monster.alive then return end
    local hit = hits[monster.id]
    if not hit or hit.target ~= monster then
        hit = { target = monster, position = monster.pos, start = game.time(), amount = 0 }
        hits[monster.id] = hit
        table.insert(numbers, hit)
    end
    hit.amount += info.amount
end)

on("ui_draw", function()
    local now = game.time()
    while numbers[1] and now - numbers[1].start >= seconds do
        table.remove(numbers, 1)
    end
    for _, hit in numbers do
        local x, y = ui.project(hit.position)
        if not x or not y then continue end
        local height = y - rise * (now - hit.start)
        ui.text(x, height, tostring(math.round(hit.amount)), { align = "center" })
    end
end)
```

**You see** a number rise from the monster for a second. Fire a shotgun across two monsters and each gets its own total for the pellets that hit it in the same step.

The number starts at the monster's centre and shows the hit before armour and difficulty.

**Change** `local rise = 0.15` to `local rise = 0.3` to move the numbers up twice as fast.

### Only head shots count

Make bullets hurt monsters only when you hit the head.

`mods/head_shots/scripts/main.luau`

```luau
local head = nil

on("map_start", function()
    head = nil
end)

on("tick", function()
    head = nil
end)

on("damage", function(thing, info)
    if thing.awake == nil then return end
    if info.kind == "head" then
        head = thing
    elseif info.kind == "shot" then
        local hitHead = head == thing
        head = nil
        if not hitHead then return false end
    end
    return nil
end)
```

**You see** a brute keep his health after a body shot, even if the shot pushes him back. Use [Name what you look at](#name-what-you-look-at) to watch his health drop with a head shot or a kick.

The game gives the extra hit for the head just before the ordinary shot. In co-op the host gets a guest's shots as `other`, so they still hurt the body.

**Change** `return false` to `return info.amount / 2` to let half the damage through on body shots.

### One second chance

Save the player from one dangerous hit on each map.

`mods/second_chance/scripts/main.luau`

```luau
local recovery = 50
local maximumFactor = 1.3
local ready = true
local saved = false

on("map_start", function()
    ready = true
    saved = false
end)

on("tick", function()
    saved = false
end)

on("damage", function(thing, info)
    if thing ~= player.get() or not thing.alive then return end
    if saved then return false end
    if not ready then return end
    local worstHit = math.ceil(info.amount * maximumFactor)
    if worstHit < thing.hp then return end
    if not thing:set_hp(recovery) then return end
    ready = false
    saved = true
    ui.message("Second chance!")
    return false
end)
```

**You see** `Second chance!` and 50 health. Even if several pellets hit you in that step, you keep the 50.

The script rounds up the hit at the hardest difficulty, so it can spend your chance even if armour would have saved you. It cannot save you from [health loss without a hit](../spec/luau-api.md#events) or set health on a guest.

**Change** `local recovery = 50` to `local recovery = 100` to come back with half your starting health.

### Dash

Push the player straight ahead when he taps Forward twice within 0.3 seconds.

`mods/dash/scripts/main.luau`

```luau
local interval = 0.3
local waitTime = 1
local speed = 1200
local firstTap = nil
local ready = 0

on("map_start", function()
    firstTap = nil
    ready = 0
end)

on("input", function(action, down)
    if action ~= "forward" or not down then return end
    local visitor = player.get()
    if not visitor or not visitor.alive then return end
    local now = game.time()
    if now < ready then return end
    if not firstTap or now > firstTap + interval then
        firstTap = now
        return
    end
    local angle = math.rad(visitor.ori.x)
    local forward = vector.create(-math.sin(angle), 0, -math.cos(angle))
    visitor:push(forward * speed)
    firstTap = nil
    ready = now + waitTime
end)
```

**You see** the ground rush past even if you look down. Wait a second before the next pair of taps.

**Change** `local interval = 0.3` to `local interval = 0.5` to give yourself half a second between taps.

## Places and doors

### Message at the door

Warn the player once on the way to the first door in [Practice Yard](#practice-yard).

`mods/message_at_door/scripts/main.luau`

```luau
local door = vector.create(0, 80, -32)
local waiting = false

on("map_start", function(map)
    waiting = map == "practice__yard"
end)

on("tick", function()
    local visitor = player.get()
    if waiting and visitor and vector.magnitude(visitor.pos - door) < 480 then
        ui.message("Three brutes in the yard. The shed holds a first-aid kit.")
        waiting = false
    end
end)
```

**You see** “Three brutes in the yard. The shed holds a first-aid kit.” as you walk towards the shotgun. It only appears on the first approach.

**Change** `< 480` to `< 200` to show the warning closer to the door.

### Jump pad

Turn the plate beyond the first door in [Practice Yard](#practice-yard) into a jump pad.

`mods/jump_pad/scripts/main.luau`

```luau
local speed = 1440

on("zone_enter", function(zone, visitor)
    if world.map_name() ~= "practice__yard" then return end
    if zone.kind ~= "xTrigMulti" or visitor ~= player.get() then return end
    if visitor.alive then
        visitor:push(vector.create(0, speed, 0))
    end
end)
```

**You see** the yard drop away as you step onto the metal square. Walk off and back on to jump again.

**Change** `local speed = 1440` to `local speed = 960` for a lower jump.

### Empty room door

Keep the treasure room shut until both guards are dead.

`mods/empty_room_door/mod.txt`

```ini
format = 1
id = empty_room_door
title = Empty Room Door
version = 1.0.0

[campaign main]
title = Empty Room Door
episode = one

[episode one]
title = Empty Room Door
maps = vault ending

[map vault]
title = The Vault
```

`mods/empty_room_door/maps/map_vault/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 640], "angle": 0},
  "exit": {"at": [0, 0, -1792], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "hall", "min": [-768, 0, -1024], "max": [768, 512, 832]},
    {"name": "vault", "min": [-384, 0, -1856], "max": [384, 384, -1088]}
  ],
  "doors": [
    {"from": "hall", "to": "vault", "kind": "destpathvator_trig", "tag": 7, "seconds": 1}
  ],
  "lights": [
    {"at": [0, 448, 320], "lamp": "lightplate1"},
    {"at": [0, 448, -704], "lamp": "lightplate1"},
    {"at": [0, 320, -1472], "lamp": "lightile03", "color": [1, 0.7, 0.3]}
  ],
  "actors": [
    {"kind": "gun_shotgun", "at": [0, 0, 448]},
    {"kind": "ammo_shell", "at": [0, 0, 256]},
    {"kind": "beast_brute", "at": [-416, 0, -704], "angle": 180, "sends": 6},
    {"kind": "beast_brute", "at": [416, 0, -704], "angle": 180, "sends": 6},
    {"kind": "toastcounter", "at": [0, 0, -512], "tag": 6, "sends": 7},
    {"kind": "armor_high", "at": [0, 0, -1408]},
    {"kind": "gun_launcher", "at": [192, 0, -1408]}
  ]
}
```

Choose **MODS → Campaigns → Empty Room Door → New**.

**You see** two brutes guarding a shut door. When the second falls, the door rises and you can take the armour and launcher on the way to the exit button.

**Change** `"seconds": 1` to `"seconds": 4` on the door line and rebuild the map to make the door rise more slowly.

### Three switches

Open a door with three switches in any order.

`mods/three_switches/mod.txt`

```ini
format = 1
id = three_switches
title = Three Switches
version = 1.0.0

[campaign main]
title = Three Switches
episode = one

[episode one]
title = Three Switches
maps = bank ending

[map bank]
title = Switch Bank
```

`mods/three_switches/maps/map_bank/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 544], "angle": 0},
  "exit": {"at": [448, 0, -1216], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "hall", "min": [-832, 0, -512], "max": [832, 448, 768], "wall": "tile336"},
    {"name": "passage", "min": [128, 0, -1280], "max": [768, 384, -576], "wall": "tile315"}
  ],
  "doors": [
    {"from": "hall", "to": "passage", "kind": "destpathvator_trig", "tag": 7, "seconds": 1}
  ],
  "lights": [
    {"at": [0, 384, 352], "radius": 1400, "lamp": "lightplate1"},
    {"at": [-288, 384, -320], "radius": 1400, "lamp": "lightplate1"},
    {"at": [448, 384, -320], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [448, 320, -992], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "switch_1", "at": [-576, 0, -448], "angle": 180, "sends": 6},
    {"kind": "switch_1", "at": [-256, 0, -448], "angle": 180, "sends": 6},
    {"kind": "switch_1", "at": [64, 0, -448], "angle": 180, "sends": 6},
    {"kind": "trigcounter", "at": [0, 0, -192], "tag": 6, "sends": 7}
  ]
}
```

Choose **MODS → Campaigns → Three Switches → New**.

**You see** three levers to the left of the door. The door rises when you pull the last one.

**Change** the end of the `trigcounter` line from `"sends": 7}` to `"sends": 7, "set": {"value": 2}}` and rebuild the map to open the door after two pulls.

### Collect to open

Open a side room when the player takes the last box of shells.

`mods/collect_to_open/mod.txt`

```ini
format = 1
id = collect_to_open
title = Collect to Open
version = 1.0.0
script = scripts/main.luau

[campaign main]
title = Collect to Open
episode = one

[episode one]
title = Collect to Open
maps = stores ending

[map stores]
title = Stores
```

`mods/collect_to_open/maps/map_stores/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 576], "angle": 0},
  "exit": {"at": [0, 0, -960], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "stores", "min": [-640, 0, -1024], "max": [640, 448, 768]},
    {"name": "locker", "min": [704, 0, -512], "max": [1216, 384, 128], "wall": "tile336"}
  ],
  "doors": [
    {"from": "stores", "to": "locker", "kind": "destpathvator_trig", "tag": 9, "seconds": 1}
  ],
  "lights": [
    {"at": [0, 384, 320], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 384, -736], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [448, 384, -192], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [960, 320, -192], "radius": 1400, "lamp": "lightplate1"}
  ],
  "actors": [
    {"kind": "gun_shotgun", "at": [0, 0, 384]},
    {"kind": "ammo_shell", "at": [-416, 0, 128]},
    {"kind": "ammo_shell", "at": [288, 0, 64]},
    {"kind": "ammo_shell", "at": [-128, 0, -608]},
    {"kind": "armor_high", "at": [960, 0, -192]}
  ]
}
```

`mods/collect_to_open/scripts/main.luau`

```luau
local door = "9"
local boxes = {}
local waiting = false

on("map_start", function()
    boxes = world.find("ammo_shell")
    waiting = true
end)

on("tick", function()
    if not waiting then
        return
    end
    for _, box in boxes do
        if box.alive then
            return
        end
    end
    world.trigger(door)
    waiting = false
end)
```

Choose **MODS → Campaigns → Collect to Open → New**.

**You see** a shotgun ahead and a door on the right. Take all three boxes to reach the armour behind the door, or go straight to the exit button.

If you save with one box left, that one box still opens the door when you load the save.

**Change** `"armor_high"` to `"gun_launcher"` and rebuild the map to put a launcher in the side room.

### Key door

Make the player find a red key before the door opens.

`mods/key_door/mod.txt`

```ini
format = 1
id = key_door
title = Key Door
version = 1.0.0

[campaign main]
title = Key Door
episode = one

[episode one]
title = Key Door
maps = lock ending

[map lock]
title = Red Lock
```

`mods/key_door/maps/map_lock/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 448], "angle": 0},
  "exit": {"at": [0, 0, -1088], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "lobby", "min": [-704, 0, -448], "max": [448, 448, 640], "wall": "tile315"},
    {"name": "landing", "min": [-320, 0, -1152], "max": [320, 384, -512], "wall": "tile336"}
  ],
  "doors": [
    {"from": "lobby", "to": "landing", "kind": "keydoor_red", "panel": "keydoor3"}
  ],
  "lights": [
    {"at": [0, 384, 288], "radius": 1400, "lamp": "lightplate1"},
    {"at": [-448, 384, -192], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [0, 384, -320], "radius": 1400, "lamp": "redlight", "color": [1, 0.2, 0.12]},
    {"at": [0, 320, -864], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "item_redkey", "at": [-448, 0, -192]}
  ]
}
```

Choose **MODS → Campaigns → Key Door → New**.

**You see** a red door ahead and the key on the left. Walk up to the door with the key and it opens.

**Change** `[-448, 0, -192]` on the `item_redkey` line to `[288, 0, -192]` and rebuild the map to put the key on the right.

### Lift

Carry the player up to the exit on a lift.

`mods/lift/mod.txt`

```ini
format = 1
id = lift
title = Lift
version = 1.0.0

[campaign main]
title = Lift
episode = one

[episode one]
title = Lift
maps = loft ending

[map loft]
title = The Loft
```

`mods/lift/maps/map_loft/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 608], "angle": 0},
  "exit": {"at": [0, 384, -704], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "shaft", "min": [-448, 0, 0], "max": [448, 832, 832], "wall": "tile336"},
    {"name": "loft", "min": [-320, 384, -768], "max": [320, 832, 0], "wall": "tile315"}
  ],
  "movers": [
    {"kind": "vator", "min": [-192, 0, 0], "max": [192, 16, 384], "texture": "tile326", "path": [{"by": [0, 368, 0], "seconds": 2, "wait": 3}]}
  ],
  "lights": [
    {"at": [0, 704, 448], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 768, -320], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ]
}
```

Choose **MODS → Campaigns → Lift → New**.

**You see** a metal plate at the foot of the high ledge. Step onto it and walk straight ahead when it reaches the upper floor.

**Change** `"seconds": 2` to `"seconds": 4` and rebuild the map to slow the lift down.

### Teleport pads

Send the player to an island and back.

`mods/teleport_pads/mod.txt`

```ini
format = 1
id = teleport_pads
title = Teleport Pads
version = 1.0.0

[campaign main]
title = Teleport Pads
episode = one

[episode one]
title = Teleport Pads
maps = island ending

[map island]
title = The Island
```

`mods/teleport_pads/maps/map_island/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 640], "angle": 0},
  "exit": {"at": [512, 0, 256], "angle": 90, "label": "leave", "tag": 3},
  "rooms": [
    {"name": "pier", "min": [-576, 0, 0], "max": [576, 768, 832], "wall": "tile315", "sky": 320},
    {"name": "gulf", "min": [-576, -640, -2944], "max": [576, 768, 0], "wall": "tile18", "sky": 960}
  ],
  "blocks": [
    {"min": [-384, -640, -2944], "max": [384, 0, -2048], "texture": "tile336"},
    {"min": [-256, 0, -2944], "max": [256, 256, -2880], "texture": "tile315"}
  ],
  "movers": [
    {"kind": "teleport", "min": [-112, 0, 112], "max": [112, 16, 336], "texture": "teleport_light", "sends": 1},
    {"kind": "teleport", "min": [128, 0, -2656], "max": [320, 16, -2464], "texture": "teleport_light", "sends": 2}
  ],
  "triggers": [
    {"kind": "zone", "min": [-64, 0, -2368], "max": [64, 160, -2240], "tag": 1},
    {"kind": "zone", "min": [192, 0, 384], "max": [320, 160, 512], "tag": 2},
    {"kind": "telezone", "min": [-576, -640, -2944], "max": [576, -320, 0], "sends": 2}
  ],
  "sky": {"light": [0.32, 0.36, 0.48], "sun": [0.7, 0.6, 0.48], "angle": 40},
  "lights": [
    {"at": [384, 256, 256], "radius": 1400, "color": [1, 0.68, 0.34]},
    {"at": [0, 256, -2688], "radius": 1400, "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "switch_1", "at": [0, 0, -2816], "angle": 180, "sends": 3}
  ]
}
```

Choose **MODS → Campaigns → Teleport Pads → New**.

**You see** a pad at the edge of the pier. Step on it, pull the lever on the island and take the pad beside it back to the exit button on the pier.

You face the same way at both ends of the trip.

**Change** `"switch_1"` to `"switch_6"` and rebuild the map to put a valve wheel on the island in place of the lever.

### Secret room

Hide armour behind a wall the player can walk through.

`mods/secret_room/mod.txt`

```ini
format = 1
id = secret_room
title = Secret Room
version = 1.0.0

[campaign main]
title = Secret Room
episode = one

[episode one]
title = Secret Room
maps = alcove ending

[map alcove]
title = The Alcove
```

`mods/secret_room/maps/map_alcove/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 576], "angle": 0},
  "exit": {"at": [320, 0, -704], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "gallery", "min": [-640, 0, -768], "max": [640, 416, 768], "wall": "tile514"},
    {"name": "alcove", "min": [-576, 0, -1408], "max": [0, 352, -832], "wall": "tile336"}
  ],
  "corridors": [
    {"from": "gallery", "to": "alcove", "width": 256, "height": 256}
  ],
  "movers": [
    {"kind": "fakemover", "min": [-416, 0, -800], "max": [-160, 256, -768], "texture": "tile315"}
  ],
  "lights": [
    {"at": [0, 352, 320], "radius": 1400, "lamp": "lightplate1"},
    {"at": [320, 352, -512], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [-288, 352, -480], "radius": 1400, "lamp": "lightplate1"},
    {"at": [-288, 288, -1120], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "armor_high", "at": [-288, 0, -1152]}
  ],
  "triggers": [
    {"kind": "secret", "min": [-576, 0, -1408], "max": [0, 192, -832]}
  ]
}
```

Choose **MODS → Campaigns → Secret Room → New**.

**You see** a patch of studded metal to the left of the exit. Walk through it to find the armour and earn a secret.

**Change** `"armor_high"` to `"food_sixpack"` and rebuild the map to hide a six-pack there.

### Back from the pit

Send the player back to the start after a missed jump.

`mods/pit_back/mod.txt`

```ini
format = 1
id = pit_back
title = Back from the Pit
version = 1.0.0

[campaign main]
title = Back from the Pit
episode = one

[episode one]
title = Back from the Pit
maps = gap ending

[map gap]
title = The Gap
```

`mods/pit_back/maps/map_gap/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 544], "angle": 0},
  "exit": {"at": [0, 0, -1152], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "run", "min": [-352, 0, -384], "max": [352, 512, 736], "wall": "tile315"},
    {"name": "bank", "min": [-352, 0, -1216], "max": [352, 512, -384], "wall": "tile336"}
  ],
  "pits": [
    {"min": [-352, -640, -384], "max": [352, 32, 0], "wall": "tile18"}
  ],
  "lights": [
    {"at": [0, 448, 288], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, -192, -192], "radius": 1400, "lamp": "redlight", "color": [1, 0.2, 0.12]},
    {"at": [0, 448, -864], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "triggers": [
    {"kind": "telezone", "min": [-352, -640, -384], "max": [352, -256, 0], "sends": 4},
    {"kind": "zone", "min": [-64, 0, 480], "max": [64, 160, 608], "tag": 4}
  ]
}
```

Choose **MODS → Campaigns → Back from the Pit → New**.

**You see** a pit lit from below between you and the exit. Walk off the edge to land back at the start with your health intact, then jump across from a walk.

**Change** the two corners on the `zone` line to `"min": [-64, 0, 256], "max": [64, 160, 384]` and rebuild the map to land closer to the edge.

### Breakable wall

Blow a hole in a cracked wall with a barrel.

`mods/breakable_wall/mod.txt`

```ini
format = 1
id = breakable_wall
title = Breakable Wall
version = 1.0.0

[campaign main]
title = Breakable Wall
episode = one

[episode one]
title = Breakable Wall
maps = breach ending

[map breach]
title = The Breach
```

`mods/breakable_wall/maps/map_breach/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 832], "angle": 0},
  "exit": {"at": [0, 0, -1024], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "range", "min": [-512, 0, -320], "max": [512, 448, 1024], "wall": "tile336"},
    {"name": "cell", "min": [-384, 0, -1088], "max": [384, 384, -384], "wall": "tile18"}
  ],
  "corridors": [
    {"from": "range", "to": "cell", "width": 320, "height": 256}
  ],
  "scales": {"breach_stone": 256},
  "movers": [
    {"kind": "explowall", "min": [-160, 0, -368], "max": [160, 256, -336], "texture": "breach_stone"}
  ],
  "lights": [
    {"at": [0, 384, 608], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 384, -64], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [0, 320, -800], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "gun_shotgun", "at": [0, 0, 640]},
    {"kind": "explobarrel", "at": [96, 0, -240]}
  ]
}
```

`mods/breakable_wall/mapskin/breach_stone.png`

[![Cracks across a brick wall](../../examples/recipes/breakable_wall/mapskin/breach_stone.png)](../../examples/recipes/breakable_wall/mapskin/breach_stone.png)

Choose **MODS → Campaigns → Breakable Wall → New**.

**You see** a shotgun and a barrel against cracked brickwork. Shoot the barrel from the shotgun’s spot to clear the way to the exit.

Bullets alone leave the wall standing.

**Change** `"gun_shotgun"` to `"gun_pistol"` and rebuild the map to try it with a pistol.

## Time and memory

### Gift once

Give the player a shotgun each time he starts a map, except when he loads a save.

`mods/gift_once/scripts/main.luau`

```luau
local gift = "gun_shotgun"
local waiting = false

on("map_start", function()
    waiting = true
end)

on("load", function()
    waiting = false
end)

on("tick", function()
    if not waiting then return end
    local visitor = player.get()
    if visitor and visitor.alive then
        waiting = false
        player.give(gift)
    end
end)
```

**You see** a shotgun in your weapons as you start. Fire a shot, save and load again to see the same shell count you saved.

If you cannot take the gift, the game leaves it at your feet.

**Change** `local gift = "gun_shotgun"` to `local gift = "gun_subgun"` to start with a submachine gun.

### Checkpoint

Make the plate in [Practice Yard](#practice-yard) a place to start again after a death.

`mods/checkpoint/scripts/main.luau`

```luau
local message = "Checkpoint"
local checkpoint = nil
local returning = false

on("map_start", function(map)
    returning = map == "practice__yard" and checkpoint ~= nil
end)

on("zone_enter", function(zone, visitor)
    if world.map_name() ~= "practice__yard" or checkpoint then return end
    if zone.kind == "xTrigMulti" and visitor.kind == "player" then
        checkpoint = zone.pos
        ui.message(message)
    end
end)

on("map_end", function(map, reason)
    if reason ~= "death" then
        checkpoint = nil
    end
end)

on("tick", function()
    if not returning then return end
    local visitor = player.get()
    if visitor and visitor.alive then
        returning = false
        visitor:set_pos(checkpoint)
    end
end)
```

**You see** `Checkpoint` when you step on the plate. Die and you start back on it, with the monsters alive again.

Leaving the map or loading a save clears the checkpoint.

**Change** `local message = "Checkpoint"` to `local message = "Start here next time"` to leave a longer note.

### Race

Time each run to the exit and keep your fastest time for each map.

`mods/race/scripts/main.luau`

```luau
local left = 0.04
local best = nil
local racing = false

on("map_start", function(map)
    best = store.get(map)
    racing = true
end)

on("load", function()
    racing = false
end)

on("ui_draw", function()
    local clock = string.format("%.2f", game.time())
    local record = if best then string.format("%.2f", best) else "none"
    local label = if racing then "Time: " else "Practice: "
    ui.text(left, 0.59, label .. clock .. "   Best: " .. record)
end)

on("map_end", function(map, reason)
    if racing and reason == "exit" then
        local time = game.time()
        if not best or time < best then
            assert(store.set(map, time))
        end
    end
end)
```

**You see** the seconds ticking beside `Best: none` on your first run. Reach the exit and start the same map again to see your time beside the clock.

Loading a save restores the records you had when you saved and marks the run `Practice`, so it cannot set a record.

**Change** `local left = 0.04` to `local left = 0.2` to move both times further right.

### Countdown

Send three brutes into [Practice Yard](#practice-yard) after a minute.

`mods/countdown/scripts/main.luau`

```luau
local seconds = 60
local warning = 10
local finish = nil

on("map_start", function(map)
    finish = nil
    if map == "practice__yard" then
        finish = game.time() + seconds
    end
end)

on("tick", function()
    if finish and game.time() >= finish then
        finish = nil
        for _, x in { -768, 0, 768 } do
            world.spawn("beast_brute", vector.create(x, 80, -960))
        end
    end
end)

on("ui_draw", function()
    if finish then
        local left = math.ceil(finish - game.time())
        local colour = if left <= warning then 0xFF3535FF else 0xFFFFFFFF
        ui.text(0.96, 0.68, tostring(left), { align = "right", size = 0.06, color = colour })
    end
end)
```

**You see** the seconds count down on the right, in red for the last ten. When the number disappears, three brutes appear between the plate and the pillars.

**Change** `local seconds = 60` to `local seconds = 15` to bring them out sooner.

### Secret counter

Add up your highest secret count on each map.

`mods/secret_counter/scripts/main.luau`

```luau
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
```

**You see** the total on the right for four seconds after each find. Enter the shed in Practice Yard on two separate runs and the total goes up only the first time.

One table holds up to 256 maps, and loading an older save brings back its counts.

**Change** `local seconds = 4` to `local seconds = 8` to show the total for twice as long.

### Death counter

Count deaths across all maps.

`mods/death_counter/scripts/main.luau`

```luau
local left = 0.04
local deaths = 0

on("map_start", function()
    deaths = store.get("deaths") or 0
end)

on("map_end", function(map, reason)
    if reason == "death" then
        assert(store.set("deaths", deaths + 1))
    end
end)

on("ui_draw", function()
    ui.text(left, 0.655, "Deaths: " .. deaths)
end)
```

**You see** `Deaths: 0` on the left the first time you play. The number goes up each time you die and follows you to the next map.

Loading a save brings back the number you had when you saved.

**Change** `"Deaths: "` to `"Lives lost: "` to give the count a different label.

## Sound and pictures

### Sound at the arch

Ring a bell the first time the player walks through an arch.

`mods/sound_at_place/mod.txt`

```ini
format = 1
id = sound_at_place
title = Sound at the Arch
version = 1.0.0

[campaign main]
title = Sound at the Arch
episode = one

[episode one]
title = Sound at the Arch
maps = arch ending

[map arch]
title = Bell Arch
```

`mods/sound_at_place/maps/map_arch/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 512], "angle": 0},
  "exit": {"at": [0, 0, -960], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "porch", "min": [-416, 0, 0], "max": [416, 480, 704], "wall": "tile336"},
    {"name": "chapel", "min": [-544, 0, -1024], "max": [544, 576, -192], "wall": "tile336"}
  ],
  "corridors": [
    {"from": "porch", "to": "chapel", "width": 384, "height": 384, "arch": 128, "frame": {"texture": "tile315"}}
  ],
  "lights": [
    {"at": [0, 416, 256], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 512, -512], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "trigsound", "at": [0, 0, -256], "tag": 5, "set": {"wname": "archbell"}}
  ],
  "triggers": [
    {"kind": "trig", "min": [-192, 0, -192], "max": [192, 384, 0], "sends": 5}
  ]
}
```

`mods/sound_at_place/assets/data3/sound_dyn/archbell.wav`

Choose **MODS → Campaigns → Sound at the Arch → New**.

**You see** a metal frame around the arch. Walk through to hear the bell, then walk back in silence.

Leave `.wav` off the name in the plan.

**Change** `"trig"` to `"trig_multi"` and rebuild the map to ring the bell each time you walk through.

### Music change

Change the music when the player enters the second room.

`mods/music_change/mod.txt`

```ini
format = 1
id = music_change
title = Music Change
version = 1.0.0

[campaign main]
title = Music Change
episode = one

[episode one]
title = Music Change
maps = alarm ending

[map alarm]
title = Alarm
bgm = @music/calm
```

`mods/music_change/maps/map_alarm/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 704], "angle": 0},
  "exit": {"at": [320, 0, -1088], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "lobby", "min": [-384, 0, 0], "max": [384, 448, 896], "wall": "tile336"},
    {"name": "hall", "min": [-320, 0, -1152], "max": [768, 512, -96], "wall": "tile315"}
  ],
  "doors": [
    {"from": "lobby", "to": "hall", "width": 320}
  ],
  "lights": [
    {"at": [0, 384, 448], "radius": 1400, "lamp": "bluelight1", "color": [0.38, 0.64, 1]},
    {"at": [0, 448, -384], "radius": 1400, "lamp": "redlight", "color": [1, 0.2, 0.12]},
    {"at": [320, 448, -896], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "setbgm", "at": [0, 0, -256], "tag": 8, "set": {"wname": "music_change__tense"}}
  ],
  "triggers": [
    {"kind": "trig", "min": [-320, 0, -320], "max": [768, 512, -96], "sends": 8}
  ]
}
```

`mods/music_change/music/calm.ogg`

`mods/music_change/music/tense.ogg`

Choose **MODS → Campaigns → Music Change → New**.

**You see** a blue lobby where a quiet tune plays. A faster pulse starts in the red hall and follows you back into the lobby.

In a plan, put the mod ID and two underscores before the track name and leave off `.ogg`.

**Change** `bgm = @music/calm` to `bgm = @music/tense` and `"music_change__tense"` to `"music_change__calm"`, then rebuild the map to play the tracks in the other order.

### Own sky

Wrap a night sky around a yard.

`mods/own_sky/mod.txt`

```ini
format = 1
id = own_sky
title = Own Sky
version = 1.0.0

[campaign main]
title = Own Sky
episode = one

[episode one]
title = Own Sky
maps = night ending

[map night]
title = Night Watch
sky = @sky/night
```

`mods/own_sky/maps/map_night/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 384], "angle": 0},
  "exit": {"at": [0, 0, -1408], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "gate", "min": [-320, 0, 0], "max": [320, 448, 576], "wall": "tile336"},
    {"name": "yard", "min": [-960, 0, -1536], "max": [960, 1024, 0], "wall": "tile18", "sky": 64}
  ],
  "blocks": [
    {"min": [-192, 0, -1536], "max": [192, 256, -1472], "texture": "tile315"}
  ],
  "sky": {"light": [0.12, 0.17, 0.32], "sun": [0, 0, 0], "angle": 0},
  "lights": [
    {"at": [0, 384, 160], "radius": 1400, "lamp": "bluelight1", "color": [0.38, 0.64, 1]},
    {"at": [0, 320, -1216], "radius": 1400, "color": [1, 0.68, 0.34]}
  ]
}
```

`mods/own_sky/sky/night/sky_bk.png`

[![The night sky behind you](../../examples/recipes/own_sky/sky/night/sky_bk.png)](../../examples/recipes/own_sky/sky/night/sky_bk.png)

`mods/own_sky/sky/night/sky_dn.png`

[![Deep blue below the horizon](../../examples/recipes/own_sky/sky/night/sky_dn.png)](../../examples/recipes/own_sky/sky/night/sky_dn.png)

`mods/own_sky/sky/night/sky_ft.png`

[![The night sky ahead](../../examples/recipes/own_sky/sky/night/sky_ft.png)](../../examples/recipes/own_sky/sky/night/sky_ft.png)

`mods/own_sky/sky/night/sky_lt.png`

[![The night sky on the left](../../examples/recipes/own_sky/sky/night/sky_lt.png)](../../examples/recipes/own_sky/sky/night/sky_lt.png)

`mods/own_sky/sky/night/sky_rt.png`

[![A green band of light under the stars on the right](../../examples/recipes/own_sky/sky/night/sky_rt.png)](../../examples/recipes/own_sky/sky/night/sky_rt.png)

`mods/own_sky/sky/night/sky_up.png`

[![Stars overhead](../../examples/recipes/own_sky/sky/night/sky_up.png)](../../examples/recipes/own_sky/sky/night/sky_up.png)

Choose **MODS → Campaigns → Own Sky → New**.

**You see** stars through the gate. Walk out and turn round to follow the green band of light along the horizon.

**Change** `"sky": 64` to `"sky": 384` on the yard line and rebuild the map to raise the rock walls.

### New texture

Replace the grey stone floor on every map that uses it.

`mods/new_texture/mod.txt`

```ini
format = 1
id = new_texture
title = New Texture
version = 1.0.0
```

`mods/new_texture/assets/data/mapskin/tile157.png`

[![A gold diamond on a blue floor tile](../../examples/recipes/new_texture/assets/data/mapskin/tile157.png)](../../examples/recipes/new_texture/assets/data/mapskin/tile157.png)

**You see** gold diamonds on blue tiles under the shotgun in [Practice Yard](#practice-yard).

**Change** the file name from `tile157.png` to `tile336.png` to put the diamonds on brickwork instead.

### New sound

Give the shotgun a laser sound on every map.

`mods/new_sound/mod.txt`

```ini
format = 1
id = new_sound
title = New Sound
version = 1.0.0
```

`mods/new_sound/assets/data3/sound/shot_single.wav`

**You see** the shotgun ahead of you in [Practice Yard](#practice-yard). Pick it up and fire a single shot to hear the laser.

**Change** the sound by copying `archbell.wav` from [Sound at the arch](#sound-at-the-arch) over `shot_single.wav` to make the shotgun ring.

### Wall sign

Point the way out with two signs of your own.

`mods/wall_sign/mod.txt`

```ini
format = 1
id = wall_sign
title = Wall Sign
version = 1.0.0

[campaign main]
title = Wall Sign
episode = one

[episode one]
title = Wall Sign
maps = bend ending

[map bend]
title = The Bend
```

`mods/wall_sign/maps/map_bend/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [128, 0, 608], "angle": 0},
  "exit": {"at": [128, 0, -960], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "entry", "min": [-128, 0, 0], "max": [1152, 416, 768], "wall": "tile315"},
    {"name": "turn", "min": [0, 0, -1024], "max": [1280, 480, -128], "wall": "tile336"}
  ],
  "corridors": [
    {"from": "entry", "to": "turn", "across": 896, "width": 320}
  ],
  "surfaces": [
    {"min": [0, 0, -8], "max": [256, 256, 8], "side": "wall", "texture": "way_right", "scale": 256, "spec": "unlit"},
    {"min": [768, 0, -1032], "max": [1024, 256, -1016], "side": "wall", "texture": "way_left", "scale": 256, "spec": "unlit"}
  ],
  "lights": [
    {"at": [192, 352, 384], "radius": 1400, "lamp": "lightplate1"},
    {"at": [896, 352, 224], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [896, 416, -608], "radius": 1400, "lamp": "lightplate1"},
    {"at": [192, 416, -800], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ]
}
```

`mods/wall_sign/mapskin/way_left.png`

[![Green EXIT sign with a yellow arrow pointing left](../../examples/recipes/wall_sign/mapskin/way_left.png)](../../examples/recipes/wall_sign/mapskin/way_left.png)

`mods/wall_sign/mapskin/way_right.png`

[![Green EXIT sign with a yellow arrow pointing right](../../examples/recipes/wall_sign/mapskin/way_right.png)](../../examples/recipes/wall_sign/mapskin/way_right.png)

Choose **MODS → Campaigns → Wall Sign → New**.

**You see** a green EXIT sign straight ahead. Take the opening on the right, then follow the second arrow left to the exit button.

A whole picture fits between two multiples of its scale along the wall, here 0 and 256 for the first sign.

**Change** the first sign by removing `, "spec": "unlit"` from its line and rebuild the map to let the room light fall on it.

## Numbers and difficulty

### Weak brutes

Cut the starting health of ordinary brutes from 170 to 1 on every map.

`mods/weak_brutes/mod.txt`

```ini
format = 1
id = weak_brutes
title = Weak Brutes
version = 1.0.0
gamedata = gamedata/brutes.gd
```

`mods/weak_brutes/gamedata/brutes.gd`

```ini
[beast_brute]
health = 1
```

**You see** the brutes on either side of Practice Yard fall on the first damaging hit.

**Change** `health = 1` to `health = 340` to give ordinary brutes twice their usual health.

### High jump

Jump higher on every map.

`mods/high_jump/mod.txt`

```ini
format = 1
id = high_jump
title = High Jump
version = 1.0.0
gamedata = gamedata/jump.gd
```

`mods/high_jump/gamedata/jump.gd`

```ini
[player]
jump_speed = 18
```

**You see** the top of the doorway drop further down the screen when you jump facing it in [Practice Yard](#practice-yard).

The highest speed the game accepts here is 25.

**Change** `jump_speed = 18` to `jump_speed = 13.5` to get the usual jump back.

### Moon

Give the player higher jumps and soft landings on every map.

`mods/moon/mod.txt`

```ini
format = 1
id = moon
title = Moon
version = 1.0.0
gamedata = gamedata/moon.gd
```

`mods/moon/gamedata/moon.gd`

```ini
[player]
gravity = 0.3
late_gravity = 0
jump_speed = 16
fall_damage = 0
```

**You see** over the pillars when you jump in the open in [Practice Yard](#practice-yard). You float back down and even a long fall costs no health on landing.

**Change** `gravity = 0.3` to `gravity = 0.2` to stay in the air longer.

### Quick pistol

Fire the pistol faster and reload a larger magazine in less time.

`mods/quick_pistol/mod.txt`

```ini
format = 1
id = quick_pistol
title = Quick Pistol
version = 1.0.0
gamedata = gamedata/pistol.gd
```

`mods/quick_pistol/gamedata/pistol.gd`

```ini
[gun_pistol]
wait = 4
magazine = 40
loaded = 40
reload = 45
```

**You see** 40 rounds in the pistol when you first pick it up. Hold Fire for a burst and press Reload to see the shorter wait.

A saved pistol keeps the rounds it had when you saved.

**Change** `wait = 4` to `wait = 9` to bring back the usual rate of fire.

### Difficulty

Give beginners a first-aid kit and put an extra guard in the hall on harder settings.

`mods/difficulty/mod.txt`

```ini
format = 1
id = difficulty
title = Difficulty
version = 1.0.0
script = scripts/main.luau

[campaign main]
title = Difficulty
episode = one

[episode one]
title = Difficulty
maps = watch ending

[map watch]
title = On Watch
```

`mods/difficulty/maps/map_watch/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 576], "angle": 0},
  "exit": {"at": [0, 0, -1472], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "post", "min": [-384, 0, 0], "max": [384, 448, 768], "wall": "tile336"},
    {"name": "hall", "min": [-768, 0, -1536], "max": [768, 512, -64], "wall": "tile315"}
  ],
  "doors": [
    {"from": "post", "to": "hall", "width": 384}
  ],
  "lights": [
    {"at": [0, 384, 384], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 448, -448], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 448, -1216], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ],
  "actors": [
    {"kind": "item_healthkit", "at": [-160, 0, 288], "skill": 3},
    {"kind": "gun_shotgun", "at": [0, 0, 224]},
    {"kind": "ammo_shell", "at": [192, 0, 224]},
    {"kind": "beast_brute", "at": [-384, 0, -1088], "angle": 180},
    {"kind": "beast_brute", "at": [384, 0, -1088], "angle": 180, "skill": 184}
  ]
}
```

`mods/difficulty/scripts/main.luau`

```luau
local seconds = 5
local difficulty = ""

on("map_start", function()
    difficulty = game.skill()
end)

on("ui_draw", function()
    if game.time() < seconds then
        ui.text(0.96, 0.23, "Skill: " .. difficulty, { align = "right" })
    end
end)
```

Choose **MODS → Campaigns → Difficulty → New**.

**You see** the difficulty near the top right. Only Visitor and Pushover have a kit on the left, and a second guard joins the first from Dominator up.

For `skill`, add the [difficulty numbers](levels.md#the-plan), so Visitor and Pushover give 1 + 2 = 3.

**Change** `"skill": 3` to `"skill": 7` on the kit line and rebuild the map to give Warrior the kit too.

## Campaigns

### Two maps

Play two maps in order with a different sky over the second.

`mods/two_maps/mod.txt`

```ini
format = 1
id = two_maps
title = Two Maps
version = 1.0.0

[campaign main]
title = Two Maps
episode = one

[episode one]
title = Two Maps
maps = blue amber ending

[map blue]
title = Blue Room

[map amber]
title = Amber Court
sky = canyon
```

`mods/two_maps/maps/map_blue/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 384], "angle": 0},
  "exit": {"at": [0, 0, -448], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "blue", "min": [-384, 0, -512], "max": [384, 416, 576], "wall": "tile315"}
  ],
  "lights": [
    {"at": [0, 352, 256], "radius": 1400, "lamp": "bluelight1", "color": [0.38, 0.64, 1]},
    {"at": [0, 352, -256], "radius": 1400, "lamp": "bluelight1", "color": [0.38, 0.64, 1]}
  ]
}
```

`mods/two_maps/maps/map_amber/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 576], "angle": 0},
  "exit": {"at": [0, 0, -704], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "amber", "min": [-704, 0, -768], "max": [704, 768, 768], "wall": "tile336", "sky": 224}
  ],
  "sky": {"light": [0.32, 0.2, 0.12], "sun": [0.7, 0.46, 0.21], "angle": 45},
  "lights": [
    {"at": [0, 352, 320], "radius": 1400, "color": [1, 0.68, 0.34]},
    {"at": [0, 352, -448], "radius": 1400, "color": [1, 0.68, 0.34]}
  ]
}
```

Choose **MODS → Campaigns → Two Maps → New**.

**You see** a blue room. Use the exit button to reach an amber courtyard under the canyon sky, then press the second button to finish.

**Change** `maps = blue amber ending` to `maps = amber blue ending` to start in the courtyard.

### Next map

Let the player choose where the same exit button leads.

`mods/next_map/mod.txt`

```ini
format = 1
id = next_map
title = Next Map
version = 1.0.0
script = scripts/main.luau

[campaign main]
title = Next Map
episode = one

[episode one]
title = Next Map
maps = fork kiln cave ending

[map fork]
title = The Fork

[map kiln]
title = The Kiln

[map cave]
title = The Cave
```

`mods/next_map/maps/map_fork/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 640], "angle": 0},
  "exit": {"at": [0, 0, -832], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "hall", "min": [-448, 0, -896], "max": [448, 448, 832], "wall": "tile315"},
    {"name": "side", "min": [576, 0, -384], "max": [1152, 384, 384], "wall": "tile336"}
  ],
  "corridors": [
    {"from": "hall", "to": "side", "across": 128, "width": 384}
  ],
  "surfaces": [
    {"min": [768, -8, 0], "max": [1024, 8, 256], "side": "floor", "texture": "tile326", "scale": 256}
  ],
  "lights": [
    {"at": [0, 384, 448], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 384, -640], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]},
    {"at": [896, 320, 128], "radius": 1400, "lamp": "bluelight1", "color": [0.38, 0.64, 1]}
  ],
  "triggers": [
    {"kind": "trig_multi", "min": [768, 0, 0], "max": [1024, 160, 256]}
  ]
}
```

`mods/next_map/maps/map_kiln/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 448], "angle": 0},
  "exit": {"at": [0, 0, -576], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "kiln", "min": [-288, 0, -640], "max": [288, 448, 640], "wall": "tile336"}
  ],
  "lights": [
    {"at": [0, 384, 224], "radius": 1400, "lamp": "redlight", "color": [1, 0.2, 0.12]},
    {"at": [0, 384, -384], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ]
}
```

`mods/next_map/maps/map_cave/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 288], "angle": 0},
  "exit": {"at": [0, 0, -448], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "cave", "min": [-608, 0, -512], "max": [608, 544, 480], "wall": "tile18", "ceiling": "tile18"}
  ],
  "lights": [
    {"at": [-256, 480, 64], "radius": 1400, "lamp": "bluelight1", "color": [0.38, 0.64, 1]},
    {"at": [256, 480, 64], "radius": 1400, "lamp": "bluelight1", "color": [0.38, 0.64, 1]},
    {"at": [0, 288, -384], "radius": 1400, "lamp": "lightile03", "color": [1, 0.68, 0.34]}
  ]
}
```

`mods/next_map/scripts/main.luau`

```luau
on("map_start", function(map)
    if map == "next_map__kiln" then
        world.set_next_map("ending")
    end
end)

on("zone_enter", function(zone, visitor)
    if zone.kind == "xTrigMulti" and visitor.kind == "player" then
        world.set_next_map("cave")
        ui.message("The exit leads to the cave.")
    end
end)
```

Choose **MODS → Campaigns → Next Map → New**.

**You see** a plate in the room on the right. Go straight to the button for the kiln or step on the plate first for the cave.

Both routes end at the next button. If you load a save in The Fork, step on the plate again to choose the cave.

**Change** `world.set_next_map("ending")` to `world.set_next_map("cave")` to visit the cave after the kiln too.

## Together

Every player runs the script. The host (player 1) decides what happens for the group. `sync.var` shares a value even with someone who joins later, while a message goes once to the players already there. Everyone needs [the same mods](multiplayer.md#host-and-join), including any edits.

### Shared score

Count the monsters your group kills on each map.

`mods/shared_score/mod.txt`

```ini
format = 1
id = shared_score
title = Shared Score
version = 1.0.0
script = scripts/main.luau
net = host_authority
```

`mods/shared_score/scripts/main.luau`

```luau
local sync = require("zt/sync")
local monsters = {}
local kills = 0

local function watch(thing)
    if net.state() ~= "joined" and string.match(thing.kind, "^beast_") then
        table.insert(monsters, thing)
    end
end

on("spawn", watch)
on("map_start", function()
    kills = 0
    table.clear(monsters)
    if net.state() == "joined" then return end
    for _, thing in world.find("*") do watch(thing) end
end)

on("tick", function()
    if net.state() == "joined" then return end
    for index = #monsters, 1, -1 do
        if monsters[index].kind == "player" then
            table.remove(monsters, index)
        elseif not monsters[index].alive then
            table.remove(monsters, index)
            kills += 1
        end
    end
    if net.is_host() then sync.var("kills", kills) end
end)

on("ui_draw", function()
    local total = sync.var("kills", nil) or kills
    ui.text(0.04, 0.43, "Total kills: " .. total)
end)
```

**You see** `Total kills: 0` on the left. After you each kill one monster, both of you and anyone who joins see `Total kills: 2`.

The host can miss monsters on a crowded map because `world.find("*")` returns at most 256 things.

**Change** `"^beast_"` to `"^beast_minibrute$"` to count only minibrutes.

### Kills of each player

Let the host count each player's monster kills on the current map.

`mods/kill_board/mod.txt`

```ini
format = 1
id = kill_board
title = Kills of Each Player
version = 1.0.0
script = scripts/main.luau
net = host_authority
```

`mods/kill_board/scripts/main.luau`

```luau
local sync = require("zt/sync")
local size = 0.022
local kills = {}

local function setScore(number, count)
    kills[number] = count
    if net.is_host() then
        sync.var("kills" .. number, count)
    end
end

on("map_start", function()
    table.clear(kills)
    for _, peer in net.peers() do setScore(peer.id, 0) end
end)

on("net_session_start", function(isHost)
    if not isHost then return end
    for number, count in kills do setScore(number, count) end
end)

on("net_leave", function(number) setScore(number, 0) end)

on("death", function(thing, killer)
    if net.state() == "joined" or not killer then return end
    if not string.match(thing.kind, "^beast_") then return end
    local number = killer.peer
    if net.state() == "none" and killer == player.get() then number = 1 end
    if number then setScore(number, (kills[number] or 0) + 1) end
end)

on("ui_draw", function()
    local players = net.peers()
    if not net.self() then players = { { id = 1, name = "You" } } end
    for row, peer in players do
        local count = sync.var("kills" .. peer.id, nil) or kills[peer.id] or 0
        local label = peer.name .. ": " .. count
        ui.text(0.22, 0.18 + row * 0.03, label, { size = size })
    end
end)
```

**You see** a list of names on the left, each with a count that goes up when that player lands the killing blow. Play alone and your line starts at `You: 0`.

A player who joins late sees the others' scores and starts at zero.

**Change** `"^beast_"` to `"^beast_brute$"` to give a point only for an ordinary brute.

### Two on a lever

Open the armoury by standing on one plate while a friend stands on the other.

`mods/two_on_a_lever/mod.txt`

```ini
format = 1
id = two_on_a_lever
title = Two on a Lever
version = 1.0.0
script = scripts/main.luau
net = host_authority

[campaign main]
title = Two on a Lever
episode = one

[episode one]
title = Two on a Lever
maps = plates ending

[map plates]
title = Two Plates
```

`mods/two_on_a_lever/maps/map_plates/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 768], "angle": 0},
  "exit": {"at": [576, 0, -704], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "hall", "min": [-832, 0, -768], "max": [832, 448, 960]},
    {"name": "armoury", "min": [-384, 0, -1472], "max": [384, 384, -832], "wall": "tile315"}
  ],
  "doors": [
    {"from": "hall", "to": "armoury", "kind": "destpathvator_trig", "tag": 7, "seconds": 1}
  ],
  "surfaces": [
    {"min": [-640, -8, -128], "max": [-384, 8, 128], "side": "floor", "texture": "tile326", "scale": 256},
    {"min": [384, -8, -128], "max": [640, 8, 128], "side": "floor", "texture": "tile326", "scale": 256}
  ],
  "lights": [
    {"at": [0, 384, 640], "radius": 1400, "lamp": "lightplate1"},
    {"at": [-512, 384, 0], "radius": 1400, "lamp": "lightile03", "color": [1, 0.65, 0.3]},
    {"at": [512, 384, 0], "radius": 1400, "lamp": "lightile03", "color": [1, 0.65, 0.3]},
    {"at": [0, 384, -576], "radius": 1400, "lamp": "lightplate1"},
    {"at": [0, 320, -1152], "radius": 1400, "lamp": "lightile03", "color": [1, 0.65, 0.3]}
  ],
  "actors": [
    {"kind": "gun_launcher", "at": [0, 0, -1152]}
  ]
}
```

`mods/two_on_a_lever/scripts/main.luau`

```luau
local sync = require("zt/sync")
local door = "7"
local plates = 0
local opened = false

on("map_start", function()
    plates = 0
    opened = false
    if net.is_host() then sync.var("open", false) end
end)

on("map_end", function()
    if net.is_host() then sync.var("open", false) end
end)

on("tick", function()
    if net.state() ~= "joined" then
        local left = 0
        local right = 0
        for _, visitor in world.find("player") do
            local position = visitor.pos
            if position.y <= 128 and math.abs(position.z) <= 128 then
                if position.x >= -640 and position.x <= -384 then left = 1 end
                if position.x >= 384 and position.x <= 640 then right = 1 end
            end
        end
        plates = left + right
        if net.is_host() then
            sync.var("plates", plates)
            sync.var("open", opened or plates == 2)
        end
    end
    if not opened and sync.var("open", nil) then opened = world.trigger(door) end
end)

on("ui_draw", function()
    local count = sync.var("plates", nil) or plates
    ui.text(0.04, 0.73, "Plates: " .. count .. "/2")
end)
```

Choose **MODS → Campaigns → Two on a Lever → New**. If you play alone, the exit button is to the right of the door.

**You see** `Plates: 1/2` when you stand on either metal square. When your friend stands on the other, the count reaches `2/2` and the door rises, so you can both step off and fetch a launcher.

**Change** `"seconds": 1` to `"seconds": 3` on the door line and rebuild the map to make the door rise more slowly.

### A gift from the host

Give everyone the same random gift every 30 seconds.

`mods/host_event/mod.txt`

```ini
format = 1
id = host_event
title = A Gift from the Host
version = 1.0.0
script = scripts/main.luau
net = host_authority
```

`mods/host_event/scripts/main.luau`

```luau
local seconds = 30
local gifts = {
    { kind = "food_soda", name = "Soda" },
    { kind = "armor_high", name = "Armour" },
    { kind = "gun_shotgun", name = "Shotgun" },
}
local nextGift = 0
local gift = nil

net.define("gift", { choice = "u8" }, { reliable = true })
net.on("gift", function(from, message)
    if from == 1 then gift = gifts[message.choice] end
end)

on("map_start", function()
    nextGift = game.time() + seconds
    gift = nil
end)

on("tick", function()
    if net.state() ~= "joined" and game.time() >= nextGift then
        nextGift = game.time() + seconds
        local choice = math.random(#gifts)
        gift = gifts[choice]
        if net.is_host() then net.send("all", "gift", { choice = choice }) end
    end
    if not gift then return end
    local visitor = player.get()
    if visitor and visitor.alive then
        if player.give(gift.kind) then
            ui.message("Gift: " .. gift.name)
        end
        gift = nil
    end
end)
```

**You see** the same notice on both screens, such as `Gift: Shotgun`. If you cannot take the gift, it stays at your feet.

**Change** `local seconds = 30` to `local seconds = 10` for a gift every ten seconds.

### Call for help

Tell the others when your health falls below 50.

`mods/chat_line/mod.txt`

```ini
format = 1
id = chat_line
title = Call for Help
version = 1.0.0
script = scripts/main.luau
net = host_authority
```

`mods/chat_line/scripts/main.luau`

```luau
local warning = 50
local recovery = 100
local seconds = 4
local ready = true
local calls = {}
net.define("help", { who = "u8" }, { reliable = true })
net.on("help", function(from, message)
    local who = if net.is_host() then from else message.who
    if net.is_host() then net.send("all", "help", { who = from }) end
    if who ~= net.self() then calls[who] = game.time() + seconds end
end)

on("net_leave", function(who) calls[who] = nil end)
on("map_start", function()
    table.clear(calls)
    ready = true
end)

on("tick", function()
    local visitor = player.get()
    if not net.self() or not visitor or not visitor.alive then return end
    if visitor.hp > recovery then ready = true end
    if not ready or visitor.hp >= warning then return end
    ready = false
    local destination = if net.is_host() then "all" else "host"
    net.send(destination, "help", { who = net.self() })
end)

on("ui_draw", function()
    for _, peer in net.peers() do
        if game.time() < (calls[peer.id] or 0) then
            ui.text(0.5, 0.35 + peer.id * 0.04, peer.name .. " needs help", { align = "center" })
        end
    end
end)
```

**You see** `Anna needs help` for four seconds when Anna drops below 50 health. She has to get above 100 before another fall below 50 sends a new line.

The [input event](scripting.md#pick-an-event) gives you game controls, so you cannot use it to type a message.

**Change** `local warning = 50` to `local warning = 75` to call for help sooner.

## The practice map

### Practice Yard

Try a script on a small map with a marked plate just outside the first door.

`mods/practice/mod.txt`

```ini
format = 1
id = practice
title = Practice Yard
version = 1.0.0

[campaign main]
title = Practice Yard
episode = one

[episode one]
title = Practice Yard
maps = yard ending

[map yard]
title = Practice Yard
```

`mods/practice/maps/map_yard/plan.txt`

```json
{
  "ambient": [0.25, 0.25, 0.28],
  "start": {"at": [0, 0, 640], "angle": 0},
  "exit": {"at": [0, 0, -2368], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "landing", "min": [-384, 0, 0], "max": [384, 448, 832]},
    {"name": "yard", "min": [-1024, 0, -2432], "max": [1024, 768, -64], "sky": 512},
    {"name": "shed", "min": [1088, 0, -1536], "max": [1536, 384, -1024]}
  ],
  "doors": [
    {"from": "landing", "to": "yard"},
    {"from": "yard", "to": "shed"}
  ],
  "pillars": [
    {"at": [-512, 0, -1280], "height": 384},
    {"at": [512, 0, -1280], "height": 384}
  ],
  "surfaces": [
    {"min": [-128, -8, -768], "max": [128, 8, -512], "side": "floor", "texture": "tile326", "scale": 256}
  ],
  "lights": [
    {"at": [0, 384, 384], "lamp": "lightplate1"},
    {"at": [1312, 320, -1280], "color": [1.0, 0.7, 0.4], "radius": 900, "lamp": "lightsquare"}
  ],
  "sky": {"light": [0.45, 0.5, 0.6], "sun": [1.0, 0.9, 0.7], "angle": 60},
  "actors": [
    {"kind": "gun_shotgun", "at": [0, 0, 256]},
    {"kind": "ammo_shell", "at": [-256, 0, 256]},
    {"kind": "ammo_shell", "at": [256, 0, 256]},
    {"kind": "beast_brute", "at": [-640, 0, -1920], "angle": 180},
    {"kind": "beast_brute", "at": [640, 0, -1920], "angle": 180},
    {"kind": "beast_minibrute", "at": [0, 0, -2112], "angle": 180},
    {"kind": "item_healthkit", "at": [1312, 0, -1280]}
  ],
  "triggers": [
    {"kind": "trig_multi", "min": [-128, 0, -768], "max": [128, 160, -512]},
    {"kind": "secret", "min": [1088, 0, -1536], "max": [1536, 160, -1024]}
  ]
}
```

**You see** a shotgun ahead of you and shells on either side. Beyond the door, the shed on the right holds a first-aid kit and the button on the far wall ends the map.

**Change** `"gun_shotgun"` to `"gun_launcher"` and rebuild the map to start with a launcher on the floor.
