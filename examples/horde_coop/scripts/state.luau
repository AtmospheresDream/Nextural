local sync = require("zt/sync")
local run = require("run")
local state = {bests={}}
local ids = "123456789ABCDEFGHIJKLMNOP"
local fields = {"seat","kills","points","downs","ups","helper","progress","choice","plate","blood","joined","lastChoice","lastSide"}
local values = {"wave","size","cleared","boxes","deadline","best_wave","best_score","best_seconds",
    "left","score","boss","chain","time","age","combo","blocked","prior"}
local rows, snapshot, sent, guest = {},nil,{},false

function state.reset(host)
    rows,snapshot,sent,guest = {},nil,{},not host
end

function state.publish(r,now)
    local stage = r.phase..r.wave
    local changed = sent.stage~=stage or sent.id~=r.id
    local roster = sent.roster
    if changed or sent.seats~=r.seats or sent.count~=r.count then
        roster = ""
        for i=1,#ids do
            local p = r.people[i]
            if p then
                roster ..= ids:sub(i,i)
                if changed then p.dirty=true end
            end
        end
    end
    local second = math.floor(now)
    if changed or sent.second~=second or sent.roster~=roster or sent.left~=r.left or sent.boss~=r.boss
        or sent.score~=r.score or sent.chain~=r.chain or sent.blocked~=r.blocked then
        local parts = {r.id,r.phase,roster}
        for i,k in values do
            local n = r[k] or 0
            parts[i+3] = if k=="time" or k=="age" or k=="combo" or k=="deadline" then math.floor(n*100+0.5) else n
        end
        if not sync.var("state",table.concat(parts,",")) then return end
        sent={stage=stage,id=r.id,second=second,roster=roster,seats=r.seats,count=r.count,
            left=r.left,boss=r.boss,score=r.score,chain=r.chain,blocked=r.blocked}
    end
    local rowsLeft = if r.count>9 then 5 else 9
    for i,p in r.people do
        if not p.dirty and not (p.rescue and now>=(p.nextRow or 0)) then continue end
        local parts = {r.id,stage}
        for j,k in fields do parts[j+2]=if k=="progress" then math.floor(p.progress*10) else p[k] or 0 end
        table.insert(parts,p.gifts)
        table.insert(parts,p.offer)
        table.insert(parts,p.name or "")
        if not sync.var("row"..i,table.concat(parts,",")) then return end
        p.dirty,p.rescue,p.nextRow=false,false,now+0.25
        rowsLeft-=1
        if rowsLeft==0 then break end
    end
end

local function read(i,value)
    local old = if i==0 then snapshot else rows[i]
    if type(value)~="string" or (old and old.raw==value) then return end
    local t = value:split(",")
    local id = tonumber(t[1])
    if not id or (snapshot and id<snapshot.id) then return end
    if i==0 then
        if #t~=#values+3 then return end
        local r = {raw=value,id=id,phase=t[2],roster=t[3]}
        for j,k in values do
            local n = tonumber(t[j+3])
            if not n then return end
            r[k]=if k=="time" or k=="age" or k=="combo" or k=="deadline" then n/100 else n
        end
        if snapshot and snapshot.id==id and snapshot.phase==r.phase and snapshot.wave==r.wave then
            r.people=snapshot.people
        end
        snapshot=r
        return true
    elseif #t>=#fields+5 then
        local p = {raw=value,id=id,stage=t[2]}
        for j,k in fields do
            p[k]=tonumber(t[j+2])
            if not p[k] then return end
        end
        p.progress,p.gifts,p.offer=p.progress/10,t[#fields+3],t[#fields+4]
        p.down=p.downs>p.ups
        local name=table.concat(t,",",#fields+5)
        if name~="" then p.name=name end
        if not rows[i] or rows[i].id<=id then rows[i]=p end
        return snapshot and id==snapshot.id and p.stage==snapshot.phase..snapshot.wave
    end
    return false
end

local function key(i) return if i==0 then "state" else "row"..i end

function state.listen(update)
    for i=0,#ids do
        sync.on_var(key(i),function(value)
            if guest and read(i,value) then update() end
        end)
    end
end

function state.pull()
    for i=0,#ids do read(i,sync.var(key(i),nil)) end
end

function state.current()
    if not snapshot then return nil end
    local people = {}
    for i=1,#snapshot.roster do
        local id=ids:find(snapshot.roster:sub(i,i),1,true)
        if not id or people[id] then return snapshot.id end
        local p=rows[id]
        if not p or p.id~=snapshot.id or p.stage~=snapshot.phase..snapshot.wave then
            p=snapshot.people and snapshot.people[id]
            if not p then return snapshot.id end
        end
        people[id]=p
    end
    snapshot.people=people
    return snapshot.id,snapshot
end

function state.merge()
    for i=1,#ids do
        local key,old = "horde_"..i,state.bests[i]
        local saved = store.get(key)
        if type(saved)=="table" and type(saved.wave)=="number" and type(saved.score)=="number"
            and type(saved.seconds)=="number" and run.better(old,saved.wave,saved.score) then state.bests[i]=saved
        elseif old and run.better(saved,old.wave,old.score) then store.set(key,old) end
    end
end
state.merge()

function state.record(r,screen,own,eligible)
    if not own.record then
        local old = state.bests[r.size]
        own.record = {previous=old,better=eligible and run.better(old,r.cleared,r.score)}
    end
    local saved,order = own.record,{}
    if saved.better then
        state.bests[r.size]={wave=r.cleared,score=r.score,seconds=math.floor(r.time)}
        local ok,err=store.set("horde_"..r.size,state.bests[r.size])
        if not ok then log.warn(err) end
    end
    for id,p in r.people do
        p.name=p.name or screen.names[id] or "Player "..id
        table.insert(order,id)
    end
    table.sort(order,function(a,b)
        local x,y = r.people[a].points,r.people[b].points
        return x>y or (x==y and a<b)
    end)
    screen.previous,screen.newBest,screen.order=saved.previous,saved.better,order
    screen.resultTime=0
end

return state
