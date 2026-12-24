local on = require("level")("skua")

local EXTRA = 0.3
local FULL_PELLET = 12
local CHECKED_PER_FRAME = 32
local SECONDS_BETWEEN_FINDS = 0.25
local SECONDS_AFTER_OVERRUN = 6
local MOST_FOUND = 256

local classes = {}
local order = {}
for name in string.gmatch([[
    xBrute xBruteMini xBruteGreen xBruteShot xBruteLaunch xBruteFlame xFemBrute xFemMach xFemRocket xFemHoming
    xFemFlame xFemInvis xFemShot xFemLaunch xJumpBrute xJumpBruteInvis xJumpBruteMach xJumpBruteLaunch
    xJumpBruteShot xJumpBruteFlame xSawBot xGunBot xFlameBot xRocketBot xLaunchBot xPlasmBot xOrbBot xSkullBot
    xWasp xWaspNest xInvader xDinoJump xDinoSmall xDinoBlue xDinoShade xBloop xMiniBloop xRocketSlug
    xRocketSlugSmall xFloater xBigEye xSmallEye xLizard xLizardRed xInsect xBigInsect xMonstHand xMonstHandLeft
    xSuperCreep xSpLaser xHunter xFrogBoss xBrainSucker xBrainPrime xBrainSuckerBoss xUndead xHollow xSpiderBomb
    xTurret xCeilTurret xShark xJelly xDeepMine xGlobule xDevilBat xWaspBrute xLargeBloop xZombieCow
]], "%S+") do
    classes[name] = true
    table.insert(order, name)
end

local foes = {}
local known = {}
local bonus = {}
local cursor = 0
local pellets = 0
local to_check = 0
local most = 0
local class_index = 0
local next_find = 0

local function add(ent)
    local id = ent.id
    if id and not known[id] then
        known[id] = true
        table.insert(foes, { ent = ent, id = id, hp = ent.hp })
    end
end

local function check(index)
    local foe = foes[index]
    local now = foe.ent.hp
    if not now or now <= 0 then
        table.remove(foes, index)
        known[foe.id] = nil
        return
    end
    local lost = foe.hp - now
    foe.hp = now
    if lost > 0 and to_check > 0 then
        table.insert(bonus, { foe = foe, amount = math.min(lost, most) * EXTRA })
    end
end

local function start()
    foes = {}
    known = {}
    bonus = {}
    cursor = 0
    pellets = 0
    to_check = 0
    class_index = 0
    next_find = 0
    local all = world.find("*")
    if #all >= MOST_FOUND then
        class_index = #order
    end
    for _, ent in all do
        if classes[ent.kind] then
            add(ent)
        end
    end
end

local function find_next()
    next_find = game.time() + SECONDS_AFTER_OVERRUN
    for _, ent in world.find(order[class_index]) do
        add(ent)
    end
    class_index -= 1
    next_find = game.time() + SECONDS_BETWEEN_FINDS
end

on("map_start", start)
on("load", start)

on("spawn", function(ent)
    local kind = ent.kind
    if kind == "xShotBull" then
        if pellets == 0 then
            local me = player.get()
            local gap = me and ent.pos - me.pos
            if not gap or math.abs(gap.x) > 8 or math.abs(gap.z) > 8 then
                return
            end
        end
        pellets += 1
    elseif classes[kind] then
        add(ent)
    end
end)

on("ui_draw", function()
    if pellets > 0 then
        most = pellets * FULL_PELLET
        pellets = 0
        to_check = #foes
    elseif class_index > 0 and to_check == 0 and game.time() >= next_find then
        find_next()
        return
    end
    for _ = 1, math.min(CHECKED_PER_FRAME, #foes) do
        if #foes == 0 then
            to_check = 0
            break
        end
        cursor = if cursor > 1 then math.min(cursor - 1, #foes) else #foes
        check(cursor)
        to_check = math.max(0, to_check - 1)
    end
end)

on("tick", function()
    if #bonus == 0 then
        return
    end
    for _, hit in bonus do
        local foe = hit.foe
        local now = foe.ent.hp
        if now and now > 0 then
            foe.hp = math.max(0, now - hit.amount)
            foe.ent:set_hp(foe.hp)
        end
    end
    bonus = {}
end)
