local waves = require("waves")
local run = {}

function run.new(id: number)
    return { id=id, phase="ready", wave=0, cleared=0, time=0, age=0, score=0, left=0, combo=0,
        chain=0, seats=0, blocked=0, size=0, count=0, people={}, events={}, head=1, shells=0, quota=0, boxes=0, live=0 }
end

local function event(r, name, id, value) r.events[#r.events+1]={name,id,value,r.wave} end

local function has(p, gift) return p.gifts:find(gift,1,true) ~= nil end

function run.offer(r,p)
    if r.wave==9 then return "K" end
    for i=r.wave,r.wave+#p.deck-1 do
        local gift = p.deck[(i-1)%#p.deck+1]
        if (gift=="M" and r.count==1) or (gift=="W" and has(p,"W")) then gift="S" end
        if not has(p,gift) then return gift end
    end
    return ""
end

function run.join(r, id)
    if r.people[id] then return end
    local deck = {"C","L","F","R","B","P","W","M","N"}
    for i = #deck, 2, -1 do
        local j = math.random(i)
        deck[i], deck[j] = deck[j], deck[i]
    end
    r.seats+=1
    local p = { seat=r.seats, dirty=true, deck=deck, kills=0, points=0, downs=0, ups=0, gifts="", choice=0, plate=0,
        offer="", blood=0, helper=0, progress=0, joined=r.wave }
    r.count,r.size,r.people[id] = r.count+1,math.max(r.size,r.count+1),p
    if r.phase=="break" then p.offer=run.offer(r,p) end
end

function run.leave(r, id)
    if not r.people[id] then return end
    r.people[id], r.count = nil, r.count - 1
    for _, p in r.people do
        if p.helper == id then p.helper,p.progress,p.rescue = 0,0,true end
    end
end

function run.start(r)
    r.phase, r.age = "count", 0
    if r.count==1 then r.people[1].gifts="W" end
end

local function wave(r)
    local number,n = r.wave+1,r.count
    local w,groups = waves[number],{}
    local left,quota = 0,r.quota
    for i = if n == 1 then 5 else 6, #w, 2 do
        local group = w[i]
        table.insert(groups, if type(group)=="table" then group[math.random(2)] else group)
    end
    local extra = if n<=4 then (n-2)*2 else 4+math.floor(2*math.sqrt(n-4))
    for i = 1, extra do
        local j = (i - 1) % (if number==10 then 2 else #groups) + 1
        local k = (i - 1) % 2 + 1
        groups[j] ..= w[3]:sub(k,k)
    end
    for _, group in groups do
        left += #group
        for i = 1, #group do
            local kind = group:sub(i,i)
            if kind=="F" and r.low then kind="S" end
            quota += waves.hp[kind] * math.sqrt(math.max(1,n/4)) / (1170*n)
        end
    end
    local shells = math.ceil(quota)
    local limit = if n==1 then 6 else math.min(14,9+2*(n-2))
    for _, p in r.people do p.choice,p.dirty = 0,true end
    event(r,"start",number,0)
    r.wave,r.phase,r.age,r.chain,r.combo,r.came,r.moved = number,"wave",0,0,0,0,0
    r.groups,r.group,r.due,r.left,r.limit,r.waiting,r.boss = groups,1,0,left,limit,false,0
    r.boxes,r.shells,r.quota = shells-r.shells,shells,quota
end

function run.next(r)
    if r.phase ~= "wave" or r.live >= r.limit or not r.due or r.age < r.due then return nil end
    if r.waiting and r.live>3 then return nil end
    return r.groups[r.group]:sub(1,1)
end

function run.replace(r,kind)
    if r.replaced or kind=="F" or kind=="S" or kind=="B" then return false end
    local replacement = if kind=="T" then "JJ" elseif kind=="M" then "J" else "B"
    r.groups[r.group] = replacement..r.groups[r.group]:sub(2)
    r.left,r.replaced = r.left+#replacement-1,#replacement
    return true
end

function run.advance(r)
    local g = r.group
    local rest = r.groups[g]:sub(2)
    r.live,r.came,r.blocked,r.failedAt = r.live+1,r.came+1,0,nil
    local replaced = r.replaced
    if replaced then r.replaced = if replaced>1 then replaced-1 else nil end
    r.waiting = false
    r.groups[g] = rest
    if rest ~= "" then return false end
    r.group, r.due = g + 1, nil
    if r.wave==10 and g==3 then
        r.boss=100
    elseif r.groups[g+1] and (r.wave~=10 or g==1 or r.live==0) then
        r.due = r.age + (if g==1 then waves[r.wave][4] else 3) / (1+math.max(0,r.count-4)/40)
        r.waiting = #r.groups==4
    end
    return true
end

function run.bossHealth(r, fraction)
    r.boss = if fraction>0 then math.clamp(math.round(fraction*50)*2,2,100) else 0
    if fraction<0.5 and r.group==4 and not r.due then r.due = r.age end
end

function run.multiplier(r, p, dist, hp, fraction, boss)
    if p.down then return 0.5 end
    local bonus = 0
    if dist <= 400 and has(p,"C") then bonus += 25 end
    if dist > 900 and has(p,"L") then bonus += 20 end
    if fraction < 0.25 and has(p,"F") then bonus += 30 end
    if r.chain == 5 and has(p,"R") then bonus += 20 end
    if hp < 60 and has(p,"S") then bonus += 30 end
    if boss and has(p,"K") then bonus += 30 end
    return 1 + math.min(40, bonus)/100
end

function run.kill(r, id, hp, monster)
    if monster then
        if monster.done then return 0 end
        monster.done=true
    end
    r.left,r.live = r.left-1,r.live-1
    if r.due and r.due<r.age and (r.live==r.limit-1 or (r.waiting and r.live==3)) then r.due=r.age end
    if r.live==0 and not r.due and r.wave==10 and r.group==3 then r.due=r.age+3 end
    local p = r.people[id]
    if not p then return 0 end
    r.chain, r.combo = math.min(5, r.chain + 1), 5
    local points = math.round(hp * (1 + (r.chain - 1)/4))
    p.dirty=true
    r.score,p.kills,p.points = r.score+points,p.kills+1,p.points+points
    if p.blood ~= r.wave and has(p,"B") then
        p.blood = r.wave
        event(r,"gift",id,0)
    end
    return points
end

function run.choose(r, id, number, round, side)
    local p = r.people[id]
    if r.id ~= number or r.wave ~= round or r.phase ~= "break" or r.age < 1
        or not p or p.choice ~= 0 or (side ~= 1 and (side ~= 2 or p.offer=="")) then return false end
    p.dirty=true
    p.choice, p.lastChoice, p.lastSide = side, r.wave, side
    if side == 2 then
        p.gifts ..= p.offer
        if p.offer == "P" then p.plate = r.wave + 1 end
    end
    event(r,"gift",id,side)
    return true
end

function run.down(r, id, number, round, serial, at: vector?)
    local p = r.people[id]
    if not p or r.id ~= number or r.wave ~= round or r.phase ~= "wave"
        or serial ~= p.ups or (p.safe or 0) > r.time then return false end
    p.at=at
    if p.down then return false end
    p.dirty=true
    p.down, p.downs = r.time, p.downs + 1
    event(r,"down",id)
    return true
end

local function up(r, id, why)
    local p = r.people[id]
    p.dirty=true
    if why=="second wind" then p.gifts=string.gsub(p.gifts,"W","") end
    p.down, p.at, p.helper, p.progress, p.safe, p.ups = nil, nil, 0, 0, r.time + 2, p.ups + 1
    event(r,"up",id,why)
end

function run.finish(r)
    if r.phase=="wave" then r.events[#r.events+1]={"end",r.wave,r.age} end
    r.events[#r.events+1]={"result"}
    r.phase,r.age = if r.cleared==10 then "won" else "over",0
end

function run.step(r, dt, helpers)
    r.age += dt
    if r.phase == "count" then
        if r.age >= 3 then wave(r) end
        return
    end
    if r.phase ~= "wave" and r.phase ~= "break" then return end
    r.time += dt
    if r.phase == "break" then
        if r.age < 5 then return end
        for id, p in r.people do
            if p.choice == 0 then
                if r.age < 12 then return end
                run.choose(r,id,r.id,r.wave,1)
            end
        end
        wave(r)
        return
    end
    r.combo = math.max(0, r.combo - dt)
    if r.combo < 1e-6 then r.combo, r.chain = 0, 0 end
    local standing = false
    for id, p in r.people do
        if p.down then
            local who = helpers[id] or 0
            local friend = r.people[who]
            if not friend or friend.down or who == id then who = 0 end
            if helpers[id]~=false and who~=p.helper then p.helper,p.progress,p.rescue = who,0,true end
            if who~=0 then
                local last = math.floor(p.progress*10)
                p.progress += dt / (if has(friend,"M") then 1.5 else 3)
                if math.floor(p.progress*10)~=last then p.rescue=true end
            end
            if r.left == 0 or p.progress >= 1 then
                up(r,id,if r.left == 0 then "wave clear" else "friend " .. who)
            elseif has(p,"W") then
                standing = true
                if r.time - p.down >= 3 then
                    up(r,id,"second wind")
                end
            end
        end
        if not p.down then standing = true end
    end
    if r.left == 0 then
        r.cleared,r.wipe = r.wave,nil
        if r.wave == 10 then run.finish(r); return end
        for _, p in r.people do p.offer,p.dirty=run.offer(r,p),true end
        event(r,"end",r.wave,r.age)
        r.phase, r.age, r.combo, r.chain, r.deadline = "break", 0, 0, 0, r.time + 12
    elseif standing then r.wipe=nil
    elseif not r.wipe then r.wipe=r.time
    elseif r.time-r.wipe>=0.099999 then run.finish(r) end
end

function run.better(old, wave, score)
    if score<=0 then return false end
    return type(old) ~= "table" or type(old.wave) ~= "number" or type(old.score) ~= "number"
        or wave > old.wave or (wave == old.wave and score > old.score)
end

return run
