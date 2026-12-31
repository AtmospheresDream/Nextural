if not player.set_down then
    on("ui_draw",function()
        ui.text(0.5,0.3,"Horde Co-op needs Nextural 1.1.0-beta.5 or newer",{align="center",size=0.021})
    end)
    return
end

local state = require("state")
local waves, run, life = require("waves"), require("run"), require("life")
local ground, hud = require("ground"), require("hud")
local v, length, fmt = vector.create, vector.magnitude, string.format
local r, me, host, online = run.new(0), 1, true, false
local bodies, living, places, pickups, corpses: {Entity} = {}, {}, {}, {}, {}
local untracked = 0
local own, screen, keys = {}, {}, {}
local refresh, scanAt, rays = 0, 0, 0
local poll, grace = 0, 0
local carried, mapped, complete, played, minimum = nil,false,false,nil,0

local function ray(a,b,id)
    rays+=1
    local hit, point, ent = world.raycast(a,b,bodies[id])
    if not hit then return nil end
    if ent then
        local k = string.lower(ent.kind or "")
        if k:find("door") or k:find("path") or k:find("vator") or k:find("mover") then return point end
        if k=="player" or k=="xitem" or k:find("_",1,true) or k:find("trig") or k:find("zone") or ent.awake~=nil then return nil end
    end
    return point
end

local floor = ground.new(ray)
local function give(kind,n,extra,count)
    own.queue = own.queue or {}
    local q = own.queue
    if not n or n>0 then q[#q+1]={kind,n or 1} end
    if extra then q[#q+1]={extra,count or 1} end
end
local function supply(body)
    local q = own.queue
    if not q or not body or not body.alive then return end
    for _=1,8 do
        local item = q[1]
        if not item then own.queue=nil; break end
        local kind = item[1]
        if item[2]>0 then
            if not player.give(kind) then break end
            item[2]-=1
            untracked+=1
            pickups[kind]=(pickups[kind] or 0)+1
        end
        if item[2]==0 then table.remove(q,1) end
    end
end
on("spawn",function(ent)
    local k = ent.kind
    if pickups[k] then
        local id = ent.id
        places[id],untracked=ent,untracked-1
        pickups[k]=if pickups[k]>1 then pickups[k]-1 else nil
    end
end)
local function receive()
    if host then return end
    local id,nextRun = state.current()
    if not id or id<minimum then return end
    local p = nextRun and nextRun.people[me]
    if id~=r.id or (p and own.seat and p.seat~=own.seat) then
        if own.marked or own.down then player.set_down(false) end
        r,own,screen.order,screen.marks,screen.pops=run.new(id),{},nil,{},{}
    elseif own.finished and screen.order then return end
    complete = nextRun~=nil
    if not complete then return end
    r=nextRun
    if r.phase=="wave" or r.phase=="break" or r.phase=="count" then
        complete=p~=nil
        if p then played,own.seat=r.id,p.seat end
    end
end
state.listen(receive)

local function reset(mode)
    mode = mode or net.state()
    online, host = mode ~= "none", mode == "none" or mode == "hosting"
    me = if online then net.self() or 1 else 1
    floor,keys,bodies,living,refresh,scanAt = ground.new(ray),{},{},{},0,0
    screen = {me=me,host=host,hold=0,names={},marks={},pops={}}
    state.reset(host)
    complete=host
    if host then
        r,own = run.new(r.id+1),{}
        run.join(r,1)
    else
        poll,grace=2,5
        state.pull()
        receive()
        if complete and own.finished then state.record(r,screen,own,false) end
    end
end

local function retire()
    for id,m in living do
        m.ent:kill()
        corpses[#corpses+1]=m.ent
        living[id]=nil
    end
end

on("net_session_start",function(isHost)
    if isHost and mapped and not online then
        online,own.marked,refresh = true,false,0
    else
        if host~=isHost then minimum,played,r,own=0,nil,run.new(0),{} end
        reset()
    end
end)
on("net_session_end",function()
    if not online then return end
    if host then
        r.phase="ready"
        if r.arrival and r.arrival.ent then r.arrival.ent:kill() end
        retire()
    end
    if own.marked then player.set_down(false) end
    mapped,minimum,played,carried=false,0,nil,nil
    reset("none")
end)
on("map_start",function()
    reset()
    places, pickups, corpses, untracked = {}, {}, {}, 0
    if carried and host then
        local id=r.id
        r,screen,own,carried = carried.run,carried.screen,carried.own,nil
        r.prior,r.id = r.id,id
    end
    mapped=true
end)
on("load",function()
    state.merge()
    if own.marked then player.set_down(false) end
    if not host then minimum=r.id+1 end
    corpses,carried={},nil
    reset()
end)
local function joined(id,name)
    if id~=me and not screen.names[id] then scanAt=0 end
    if host and r.phase~="won" and r.phase~="over" then run.join(r,id) end
    screen.names[id]=name
end
on("net_join",joined)
on("net_leave",function(id)
    if host and r.phase ~= "over" and r.phase ~= "won" then run.leave(r,id) end
    bodies[id],screen.names[id] = nil,nil
end)
local function grant(round, side)
    if own.dead then return end
    local key = if side == 0 then "blood" else "supply"
    if (own[key] or 0)>=round then return end
    if side == 0 then give("item_hp")
    elseif side == 1 then
        local items = waves.supplies[round]
        give(items[3],1,items[4])
    end
    own[key]=round
end

local function rise(serial)
    if serial <= (own.ups or 0) or own.dead then return end
    player.set_down(false)
    life.up(own)
    give("item_hp",3)
    own.ups,own.marked=serial,false
end

local function pop(data) table.insert(screen.pops,{pos=data.pos,points=data.points,age=0}) end

local function reliable(name,field,receive)
    field.run,field.wave="u32","u8"
    net.define(name,field,{reliable=true})
    net.on(name,function(id,d)
        if complete and d.run==r.id and d.wave==r.wave and (if host then id>1 else id==1) then receive(id,d) end
    end)
end
reliable("choose",{side="u8"},function(id,d) if host then run.choose(r,id,d.run,d.wave,d.side) end end)
reliable("down",{serial="u16",seat="u32",at="vec3"},function(id,d)
    local p = r.people[id]
    if host and p and p.seat==d.seat then
        run.down(r,id,d.run,d.wave,d.serial,d.at)
    end
end)
reliable("up",{serial="u16"},function(_,d) if not host then rise(d.serial) end end)
reliable("gift",{side="u8"},function(_,d)
    if not host and d.side<=2 and d.wave>0 and (d.side==0 or d.wave<10) then grant(d.wave,d.side) end
end)
net.define("kill",{run="u32",pos="vec3",points="f32"})
net.on("kill",function(id,d) if not host and id==1 and d.run==r.id then pop(d) end end)
net.define("marker",{slot="u8",pos="vec3"})
net.on("marker",function(id,d)
    if not host and id==1 and r.phase=="wave" then screen.marks[d.slot]={pos=d.pos,age=0} end
end)
local function emit(ending)
    while r.events[r.head] do
        local name,id,value,round = table.unpack(r.events[r.head])
        if name=="start" or name=="end" then
            log.info(fmt("Wave %d %s %.1fs, %d came, %d moved",id,name,value,r.came,r.moved))
        elseif name=="result" then
            log.info(fmt("Run %s, %d cleared, %g points in %.1fs",r.phase,r.cleared,r.score,r.time))
        elseif name=="down" then log.info("Down",id)
        elseif r.people[id] and not ending then
            local p = r.people[id]
            if name=="up" then log.info("Rescue",id,value) end
            if id==me then
                if name=="up" then rise(p.ups) else grant(round,value) end
            else
                local data = {run=r.id,wave=round}
                if name=="up" then data.serial=p.ups else data.side=value end
                if not net.send(id,name,data) then log.warn("Could not send",name,id) end
            end
        end
        r.head+=1
    end
    if r.head>1 then r.events,r.head={},1 end
end

on("input",function(action,down)
    local press = down and not keys[action]
    keys[action]=down
    if not complete or not press or r.phase~="break" or r.age<1 or (action~="kick" and action~="use") then return end
    local side = if action=="use" then 1 else 2
    if host then run.choose(r,me,r.id,r.wave,side)
    elseif not net.send("host","choose",{run=r.id,wave=r.wave,side=side}) then log.warn("Choice failed") end
end)
local function peer(ent)
    return ent and (if online then ent.peer elseif ent==player.get() then 1 else nil)
end
on("damage",function(ent,info)
    if not complete then return nil end
    local m = living[ent.id]
    if not m or m.ent~=ent then
        if ent~=bodies[me] and ent~=player.get() then return nil end
        if (screen.shield or 0)>0 or (not own.finished and (r.phase=="won" or r.phase=="over")) then return false end
        if r.phase~="wave" then return nil end
        local _,skill = game.skill()
        return life.hit(own,ent.hp or 0,info.amount,skill)
    end
    if r.phase~="wave" or m.done then return nil end
    local amount = if m.boss then info.amount/(1+0.7*(if r.count<=4 then r.count else 4+math.sqrt(r.count-4))) else info.amount
    if info.kind=="script" and info.amount<=0.11 then return if m.boss then amount else nil end
    local p = r.people[peer(info.source)]
    if #corpses<=110 and (not p or (not p.down and (p.gifts=="" or p.gifts=="W"))) then
        return if m.boss then amount else nil
    end
    local hp = ent.hp or m.hp
    if p and p.down then amount*=0.5
    elseif p and p.gifts~="" then
        local source = info.source
        local a,b = source.pos,ent.pos
        if a and b then amount *= run.multiplier(r,p,length(a-b),source.hp or 100,hp/m.hp,m.boss) end
    end
    return if #corpses>110 and amount>=hp then 1000000 else amount
end)
on("death",function(ent,killer)
    if r.phase~="wave" then return end
    local m = living[ent.id]
    if not m or m.ent~=ent then return end
    if m.boss then run.bossHealth(r,0) end
    local points = run.kill(r,peer(killer),m.hp,m)
    living[ent.id]=nil
    corpses[#corpses+1]=ent
    local pos = ent.pos
    if points>0 and pos then
        local data = {run=r.id,pos=pos,points=points}
        pop(data)
        if online then net.send("all","kill",data) end
    end
end)
local function findPlayers()
    if not host or not online then return false end
    for id in screen.names do
        if id==me then continue end
        local ent = bodies[id]
        local stale = ent and ent.peer~=id
        if not stale and (ent or floor.now<scanAt) then continue end
        local found = {}
        for peerId,cached in bodies do
            if cached.peer==peerId then found[peerId]=cached end
        end
        for _,playerEnt in world.find("player") do
            local peerId = playerEnt.peer
            if peerId then found[peerId]=playerEnt end
        end
        scanAt,bodies=floor.now+1,found
        return true
    end
    return false
end

local function players(dt,body)
    refresh -= dt
    local sweep=refresh<=0
    if sweep then
        refresh = 0.2
        if online then for _,info in net.peers() do joined(info.id,info.name) end end
    end
    local i=screen.corpse or 0
    for _=1,math.min(#corpses,12) do
        if i<1 or i>#corpses then i=#corpses end
        local ent=corpses[i]
        if ent.alive then ent:kill()
        elseif not ent.pos then
            corpses[i]=corpses[#corpses]
            corpses[#corpses]=nil
        end
        i-=1
    end
    screen.corpse=i
    local crowd = host and r.count>4
    local scanned = (not crowd or sweep or floor.now>=scanAt) and findPlayers()
    if crowd and not scanned and floor.now>=scanAt then scanAt=floor.now+0.2 end
    bodies[me]=body
    local views,helpers = {},{}
    screen.step=((screen.step or 0)+1)%4
    for id,ent in bodies do
        local p = r.people[id]
        if r.phase=="wave" and p and p.down then continue end
        local previous=crowd and not scanned and id~=me and floor.views and floor.views[id]
        if previous and id%4~=screen.step and floor.now-previous.at<0.067 then
            views[id]=previous
            continue
        end
        local pos = ent.pos
        if not pos or not ent.alive then continue end
        local eye,dir
        if id==me then eye,dir=player.view() end
        if not dir then
            local a = math.rad(ent.ori.x)
            dir=v(-math.sin(a),0,-math.cos(a))
        end
        views[id]={pos=pos,eye=eye or pos+v(0,61,0),dir=dir,at=floor.now}
    end
    if not host or r.phase~="wave" then return views,helpers,scanned end
    local first=r.nextRescue or 1
    for i=0,24 do
        local id=(first+i-1)%25+1
        local p=r.people[id]
        local pos = p and p.down and ((bodies[id] and bodies[id].pos) or p.at)
        if not pos then continue end
        local prior = views[p.helper]
        if prior and length(pos-prior.pos)<=120 then
            if rays>=20 then helpers[id]=false; continue end
            r.nextRescue=id%25+1
            if not ray(pos,prior.pos) then helpers[id]=p.helper; continue end
        end
        local start=p.nextFriend or 1
        for j=0,24 do
            if rays>=20 then break end
            local other=(start+j-1)%25+1
            local view=views[other]
            if not view or other==p.helper or length(pos-view.pos)>120 then continue end
            if crowd then r.nextRescue,p.nextFriend=id%25+1,other%25+1 end
            if not ray(pos,view.pos) then
                helpers[id]=other
                if crowd then break end
            end
        end
    end
    return views,helpers,scanned
end

local function wake(m)
    local target = bodies[m.target]
    if target and target.alive and m.ent:hurt(0.1,target) then m.target=nil end
end

local function arrive()
    local m = r.arrival
    local ent = m.ent
    local id = ent.id
    m.hp = ent.hp or waves.hp[m.kind]
    local last = run.advance(r)
    r.arrival,living[id],places[id]=nil,m,ent
    ground.used(floor,m.pos,m.dir)
    if last then floor.last,floor.side=floor.side,nil end
    wake(m)
end

local function arrivals()
    for _=1,if floor.crowd then 1 else 2 do
        local kind = run.next(r)
        if not kind then break end
        if kind=="F" and r.low then kind="S" end
        local wait = r.age-r.due+1e-6
        local pos,id,dir = ground.pick(floor,waves.height[kind],wait,nil,waves.lift[kind])
        if pos then
            local m = {kind=kind,boss=kind=="F" or kind=="S",since=r.age,near=math.huge,pos=pos,dir=dir,target=id}
            r.arrival=m
            m.ent=world.spawn("beast_"..waves.kinds[kind],pos,nil)
            if m.ent then arrive(); continue end
            r.arrival=nil
            r.failedAt=r.failedAt or r.age
            r.blocked=if r.age-r.failedAt>5 then 2 else 0
            if wait>=5 then continue end
        elseif floor.left<(if waves.height[kind] then 12 else 4) then
            break
        elseif wait>=5 then
            floor.searched=(floor.searched or 0)+floor.batch
            if floor.searched<math.max(#floor.spots,if floor.lower then #floor.lower else 0) then break end
            if wait>=7 and run.replace(r,kind) then continue end
        end
        if not pos and wait>=14 and r.blocked~=2 then r.blocked=1 end
        break
    end
end

local function track()
    local slot, pending = 0, false
    local nextCheck,oldest=nil,r.age
    for _,m in living do
        local check=m.check or 0
        if not m.done and check<=oldest then
            nextCheck,oldest=m,check
        end
    end
    for id,m in living do
        if r.left<=3 then slot+=1 end
        if m.done then living[id]=nil; continue end
        if m~=nextCheck and not m.boss and not m.missing then continue end
        local pos = m.ent.pos
        if m.boss then run.bossHealth(r,(m.ent.hp or 0)/m.hp) end
        if not pos or not m.ent.alive then
            if m.missing then
                if m.boss then run.bossHealth(r,0) end
                run.kill(r,nil,0,m)
                living[id]=nil
                if pos then corpses[#corpses+1]=m.ent end
            end
            m.missing,pending=true,true
            continue
        end
        m.missing=nil
        if m~=nextCheck then continue end
        m.check=r.age+0.25
        local nearest,d = ground.nearest(floor.views,pos)
        if m.target then
            m.target=nearest or m.target
            wake(m)
        end
        if d<=m.near-60 then m.near,m.since,m.move=d,r.age,nil end
        if r.age-m.since>=6 and nearest then
            local to=ground.relocate(floor,m,pos,waves.height[m.kind],waves.lift[m.kind])
            if m.move then m.check=r.age end
            if to and m.ent:set_pos(to) then
                ground.used(floor,to,nil)
                m.near,m.since,r.moved=math.huge,r.age,r.moved+1
            end
        end
        if r.left<=3 then
            screen.marks[slot]={pos=pos,age=0}
            if online then net.send("all","marker",{slot=slot,pos=pos}) end
        end
    end
    return pending
end

local function refills() return if r.age<25 then 0 else 1+(r.age-25)//20 end

local function localPlayer(dt,body)
    local p = r.people[me]
    if not p or (not body and not own.armed) then return end
    local hp = body and body.hp or 0
    if hp>0 and not own.started and (r.phase=="count" or (r.phase=="wave" and r.wave==1 and p.joined==0)) then
        give("item_hp",math.ceil((200-hp)/20))
        own.started=true
    end
    if r.phase~="wave" and r.phase~="break" then return end
    if hp<=0 then
        if host then run.finish(r); return end
        own.dead,own.down,own.marked=true,true,false
    else
        if own.dead or not own.armed then
            if own.dead and r.phase=="wave" then own.wave,own.refills,own.report,own.retry=r.wave,refills(),true,0 end
            give("gun_shotgun",1,if own.dead or p.joined>0 then "ammo_shell" else nil,3)
            own.dead,own.armed=nil,true
        end
        if p.ups>(own.ups or 0) then rise(p.ups) end
        if r.phase=="break" and (own.down or own.pending) then
            player.set_down(false)
            own.down,own.marked,own.pending=false,false,nil
        end
        if p.lastChoice and p.lastChoice>(own.supply or 0) then grant(p.lastChoice,p.lastSide) end
        if p.blood>(own.blood or 0) then grant(p.blood,0) end
        if r.phase=="break" and own.healed~=r.wave then
            give("item_hp",math.max(0,math.ceil((150-hp)/20))+(if p.gifts:find("N") then 2 else 0))
            own.healed=r.wave
        elseif r.phase=="wave" and own.wave~=r.wave then
            local count = refills()
            local armour = p.plate>0 and (r.wave-p.plate)%2==0
            give("ammo_shell",if p.joined==r.wave then 0 else r.boxes,if armour then "armor_low" else nil)
            own.wave,own.refills=r.wave,count
        end
        if r.phase=="wave" and p.down and p.ups==(own.ups or 0) then own.down=true end
        if life.step(own,hp,dt) then
            if not own.marked then own.marked,own.spot=player.set_down(true),body.pos end
            local pos = life.pin(own.spot,body.pos)
            if pos then body:set_pos(pos) end
        end
    end
    if own.down and (not p.down or own.report) and r.phase=="wave" and (own.ups or 0)==p.ups then
        if host then run.down(r,me,r.id,r.wave,p.ups)
        elseif body and body.pos and (own.retry or 0)<=r.time then
            own.report=not net.send("host","down",{run=r.id,wave=r.wave,seat=p.seat,serial=p.ups,at=body.pos})
            own.retry=r.time+0.25
        end
    end
end

local function ready(dt,body)
    local used = untracked
    for id,ent in places do if ent.pos then used+=1 else places[id]=nil end end
    local full = used>106
    local room = math.max(#floor.spots,if floor.lower then #floor.lower else 0)
    screen.prompt = if full then "This map is full of bodies. Start it again."
        elseif room<4 then "Too little room here. Walk on." else "Hold USE to start"
    if full or room<4 or not keys.use or not body or not body.alive then screen.hold=0; return end
    screen.hold+=dt
    if screen.hold<1 then return end
    local fresh=run.new(r.id+1)
    run.join(fresh,1)
    if online then for _,info in net.peers() do run.join(fresh,info.id) end end
    r,own,screen.hold,screen.marks,screen.pops=fresh,{},0,{},{}
    floor.side,floor.last=nil,nil
    local best=state.bests[r.size]
    if best then
        r.best_wave,r.best_score,r.best_seconds=best.wave,best.score,best.seconds
    end
    run.start(r)
    log.info(fmt("Run start, %d places, %d player%s, %s, %s",room,r.count,if r.count==1 then "" else "s",game.skill(),world.map_name()))
end

local function result(ending)
    if own.finished or (r.phase~="won" and r.phase~="over") then return end
    player.set_down(false)
    if not host then r=table.clone(r) end
    if not ending then retire() end
    state.record(r,screen,own,host or played==r.id or played==r.prior)
    own.down,own.finished,screen.shield=false,true,4
end
on("map_end",function(_,reason)
    if not host then
        complete=false
        if reason=="death" then
            own.armed,own.dead,own.marked,own.pending=false,true,false,nil
            own.down=r.phase=="wave"
        else minimum=r.id+1 end
    elseif reason=="death" then
        if r.phase=="wave" or r.phase=="break" then run.finish(r) end
        if r.phase=="won" or r.phase=="over" then
            own.queue=nil
            carried={run=r,screen=screen,own=own}
            emit(true)
            result(true)
        end
    end
end)
on("tick",function(dt)
    if not host and mapped then
        poll-=dt
        grace-=dt
        if minimum>0 and grace<=1e-6 and not complete then minimum,poll=0,0 end
        if poll<=1e-6 then
            poll=2
            state.pull()
            receive()
        end
    end
    if not complete then return end
    screen.resultTime=if screen.order then (screen.resultTime or 0)+dt else 0
    rays=0
    if untracked>0 then table.clear(pickups) end
    screen.shield=math.max(0,(screen.shield or 0)-dt)
    if host then
        if r.arrival and r.arrival.ent then arrive() end
        if r.events[1] then emit() end
    end
    local body = player.get()
    localPlayer(dt,body)
    local views,helpers,scanned = players(dt,body)
    if host then
        ground.begin(floor,dt,views)
        r.low = floor.frog==false
        if r.phase=="ready" or own.finished then ready(dt,body)
        else run.step(r,dt,helpers) end
        if r.events[1] then emit() end
        if not scanned then
            if r.phase=="wave" and not track() then arrivals() end
            ground.scan(floor)
        end
    else
        r.age+=dt
        if r.phase=="wave" or r.phase=="break" then r.time+=dt end
        r.combo=math.max(0,r.combo-dt)
    end
    local boxes = refills()
    if r.phase=="wave" and own.wave==r.wave and boxes>own.refills then
        if not own.down then give("ammo_shell") end
        own.refills=boxes
    end
    result()
    if host and online then state.publish(r,floor.now) end
    if own.queue then supply(body) end
    for i=#screen.pops,1,-1 do
        local p=screen.pops[i]
        p.age+=dt
        if p.age>=0.8 then table.remove(screen.pops,i) end
    end
    local view=views[me]
    for slot,m in screen.marks do
        m.age+=dt
        if not view or m.age>0.5 or r.left>3 or r.phase~="wave" then screen.marks[slot]=nil
        else
            if m.show~=nil then continue end
            local delta=m.pos-view.eye
            m.turn=if vector.cross(view.dir,delta).y>0 then "<" else ">"
            m.show=length(delta)>400 or vector.dot(delta,view.dir)<0 or ray(view.eye,m.pos)~=nil
        end
    end
end)
on("ui_draw",function() if complete then hud.draw(r,screen,own) end end)
