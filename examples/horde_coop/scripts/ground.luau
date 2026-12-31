local ground = {}
local v, length, dot = vector.create, vector.magnitude, vector.dot
local up, chest = v(0,1,0), v(0,80,0)
local steps = {v(160,0,0),v(-160,0,0),v(0,0,160),v(0,0,-160)}
local neighbours = table.clone(steps)
for _,x in {160,-160} do
    for _,z in {160,-160} do table.insert(neighbours,v(x,0,z)) end
end

function ground.new(ray)
    return {ray=ray, spots={}, recent={}, next=0, now=0, left=40}
end

function ground.nearest(views, pos, minimum)
    local nearest, distance = nil, math.huge
    for id, view in views do
        local d = length(pos - view.pos)
        if minimum and d<=minimum then return nil,d end
        if d < distance then nearest, distance = id, d end
    end
    return nearest, distance
end

local function step(ray, a, b, drop)
    local floor = ray(b + up*252, b - up*(drop+2))
    if not floor or floor.y < a.y-drop or floor.y > a.y+250 then return nil end
    if ray(a + chest, floor + chest) then
        local high = up * (math.max(a.y,floor.y) + 80)
        local p, q = a - up*a.y + high, floor - up*floor.y + high
        if ray(a+chest,p) or ray(p,q) or ray(q,floor+chest) then return nil end
    end
    return floor
end

local function cast(g,a,b,id)
    g.left -= 1
    return g.ray(a,b,id)
end

local function search(g, views, drop)
    local function ray(a,b,id)
        if g.left == 0 then coroutine.yield() end
        return cast(g,a,b,id)
    end
    local seen, queue, spots, frog = {}, {}, {}, false
    local function key(p) return v(math.round(p.x/160),0,math.round(p.z/160)) end
    for id, view in views do
        local p = ray(view.pos, view.pos - up*320,id)
        if p and not seen[key(p)] then
            seen[key(p)] = p
            table.insert(queue,{pos=p,root=p,walk=0})
        end
    end
    local i = 1
    while i <= #queue do
        local a = queue[i]
        i += 1
        for _, d in steps do
            local k = key(a.pos + d)
            if seen[k] or a.walk + 160 > 1800 then continue end
            local mid = step(ray,a.pos,a.pos+d*0.5,drop)
            local p = mid and step(ray,mid,mid+d*0.5,drop)
            if not p or p.y < a.pos.y-drop or p.y > a.pos.y+250 then continue end
            local walk = a.walk + length(p-a.pos)
            if walk > 1800 then continue end
            seen[k] = p
            local cell = { pos=p, root=a.root, walk=walk, parent=a }
            table.insert(queue,cell)
            local _, nearest = ground.nearest(views,p+chest)
            if walk < 500 or nearest < 450 or walk > nearest*1.6 then continue end
            local via = a
            local high = if drop>48 then up*math.max(0,a.root.y-p.y) else v(0,0,0)
            while via do
                if not ray(p+chest,via.pos+chest) and not ray(via.pos+chest+high,a.root+chest) then
                    table.insert(spots,{pos=p,via=via.pos,walk=walk,high=high})
                    break
                end
                via = via.parent
            end
        end
    end
    for j,s in spots do
        if j % 16 == 0 then coroutine.yield() end
        local wide, centre = true,key(s.pos)
        for _,d in neighbours do
            local other = seen[centre+d/160]
            if not other or math.abs(other.y-s.pos.y)>48 then wide=false; break end
        end
        if wide then
            local ceiling = ray(s.pos+up*4,s.pos+up*480)
            s.room = if ceiling then ceiling.y-s.pos.y else 480
            if not ceiling then frog=true end
        end
    end
    return spots,frog
end

function ground.begin(g, dt, views)
    g.left, g.now, g.views = 40, g.now+dt, views
    g.placed = false
    local observers=0
    for _ in views do observers+=1 end
    g.crowd=observers>9
    g.batch=if g.crowd then 8 elseif observers>4 then 24 else 320
    if not g.crowd or (g.probe and g.now-g.probe.at>0.4) then g.probe=nil end
    while g.recent[1] and g.now-g.recent[1].time >= 3 do table.remove(g.recent,1) end
    if g.work and coroutine.status(g.work)=="dead" then g.work,g.next=nil,0 end
    if not g.work and g.now>=g.next and next(views) then
        g.work,g.next = coroutine.create(function()
            local spots,frog = search(g,views,48)
            if #spots>=8 then return spots,frog end
            local lower,tall = search(g,views,250)
            return spots,frog or tall,lower
        end),g.now+5
    end
end

function ground.scan(g)
    if not g.work or g.placed or g.left<=0 then return end
    g.left=math.min(if g.crowd then 16 else 24,g.left)
    local ok,spots,frog,lower = coroutine.resume(g.work)
    if not ok then g.work,g.next=nil,0
    elseif spots then
        g.spots,g.frog,g.lower,g.cursor,g.lowerCursor = spots,frog,lower,1,1
        g.far,g.lowerFar,g.searched=nil,nil,0
        g.work = nil
    end
end

local function hidden(g,p,height,lift,trial)
    local top, feet = p+up*(height-4),p+up*8
    for id, view in g.views do
        local eye = view.eye
        if trial and trial.checked[id] and length(trial.checked[id]-eye)<48 then continue end
        if g.left < 3 then
            g.probe=trial
            return false
        end
        if not cast(g,eye,top,id) or not cast(g,eye,p+up*(lift or 80),id)
            or not cast(g,view.pos-chest+up*8,feet,id) then return false end
        if trial then trial.checked[id]=eye end
    end
    return true
end

local function valid(g,s,height,exposed,owner,lift,trial)
    local p = s.pos
    local floor = cast(g,p+chest,p-up*8)
    local clearance = height or math.max(160,(lift or 80)+60)
    if not floor or length(floor-p)>4 or cast(g,p+up*4,p+up*clearance)
        or cast(g,p+chest,s.via+chest) or cast(g,s.via+chest+(s.high or v(0,0,0)),g.views[owner].pos,owner) then return false end
    if height then
        for _,d in neighbours do
            if not cast(g,p+d+up*50,p+d-up*50) then return false end
        end
    end
    return exposed or hidden(g,p,clearance,lift,trial)
end

local cone = math.cos(math.rad(55))

local function outside(views,p,limit)
    for _,view in views do
        local delta = p-view.eye
        if dot(delta,view.dir)>=limit*length(delta) then return false end
    end
    return true
end

local function free(g,p)
    for _,r in g.recent do if length(p-r.pos)<250 then return false end end
    return true
end

local function farthest(g,spots,height,lift,offset,wait)
    local best = {}
    local minimum = if wait>=14 then 600 elseif wait>=10 then 900 else 700
    local cursor = if spots==g.spots then "far" else "lowerFar"
    for _=1,math.min(#spots,g.batch) do
        local i = g[cursor] or #spots
        local s = spots[i]
        g[cursor] = if i>1 then i-1 else nil
        if height and (s.room or 0)<height or (s.skip or 0)>g.now then continue end
        local p = s.pos+offset
        local id,d = ground.nearest(g.views,p,minimum)
        if not id or d>1800 or s.walk>d*1.6 or (wait<10 and not outside(g.views,p,cone)) or not free(g,p) then continue end
        local j = 1
        while best[j] and best[j].d>=d do j+=1 end
        table.insert(best,j,{spot=s,id=id,d=d})
        best[4]=nil
        if best[3] then minimum=best[3].d end
    end
    for _,pick in best do
        if g.left<(if height then 12 else 4) then break end
        local s = pick.spot
        if valid(g,s,height,true,pick.id,lift) then
            local p = s.pos+offset
            return p,pick.id,(p-g.views[pick.id].pos)/pick.d
        end
        s.skip=g.now+0.5
    end
    return nil
end

local function reachable(s,p,d,lost)
    return d>=450 and d<=1800 and s.walk<=d*1.6 and (not lost or (d>=500 and d<=1100 and length(p-lost)>=250))
end

local function pick(g,spots,height,wait,lost,lift)
    local n = #spots
    if n==0 or not next(g.views) or g.left<(if height then 12 else 4) then return nil end
    local offset = up*(lift or 80)
    if wait>=5 then return farthest(g,spots,height,lift,offset,wait) end
    local target: vector? = if lost or wait>=3 then nil else g.side or (g.last and -g.last)
    local chosen, rank, dir, owner, exposed = nil, -math.huge, nil, nil, false
    local cursor = if spots==g.spots then "cursor" else "lowerCursor"
    for _ = 1, math.min(n,g.batch,16) do
        local index = g[cursor] or 1
        local s = spots[index]
        g[cursor] = index % n + 1
        if height and (s.room or 0)<height then continue end
        if wait<3 and (s.visible or 0)>g.now then continue end
        local p = s.pos+offset
        local id,d = ground.nearest(g.views,p)
        if not reachable(s,p,d,lost) then continue end
        local facing = (p-g.views[id].pos)/d
        local angle = if target then dot(facing,target) else 0
        if target and g.side and angle<0.4 then continue end
        local behind = wait>=3 and d>900 and outside(g.views,p,0)
        if not behind and (s.visible or 0)>g.now then continue end
        local value = if behind then d+2000 else d+angle*2000
        if value>rank and free(g,p) then chosen,rank,dir,owner,exposed = s,value,facing,id,behind end
    end
    if chosen then
        local trial=if (g.crowd or lost) and not exposed then
            {spot=chosen,pos=chosen.pos+offset,height=height,lift=lift,at=g.now,checked={}} else nil
        if valid(g,chosen,height,exposed,owner,lift,trial) then return chosen.pos+offset,owner,dir end
        if not g.probe then chosen.visible=g.now+2 end
    end
    return nil
end

function ground.pick(g,height,wait,lost,lift)
    local trial=g.probe
    g.probe=nil
    if trial and wait<5 and trial.lift==lift and trial.height==height then
        if g.left<(if height then 12 else 4) then g.probe=trial; return nil end
        local id,d = ground.nearest(g.views,trial.pos)
        if id and reachable(trial.spot,trial.pos,d,lost) and free(g,trial.pos) then
            if valid(g,trial.spot,height,false,id,lift,trial) then
                return trial.pos,id,(trial.pos-g.views[id].pos)/d
            end
            if not g.probe then trial.spot.visible=g.now+2 end
            return nil
        end
    end
    local pos,id,dir = pick(g,g.spots,height,wait,lost,lift)
    if pos or not g.lower or g.probe then return pos,id,dir end
    return pick(g,g.lower,height,wait,lost,lift)
end

function ground.relocate(g,m,pos,height,lift)
    local move=m.move
    if not move or g.now-move.at>1 or length(move.from-pos)>=48 then
        move={from=pos,at=g.now,checked={}}
        m.move=move
    end
    for id,view in g.views do
        if move.checked[id] and length(move.checked[id]-view.eye)<48 then continue end
        if g.left<2 then return nil end
        if not cast(g,view.eye,pos,id) or not cast(g,view.eye,pos+up*48,id) then
            m.move=nil
            return nil
        end
        move.checked[id]=view.eye
    end
    if g.left<(if height then 12 else 4) then return nil end
    local spawn=g.probe
    g.probe=move.probe
    local to=ground.pick(g,height,0,pos,lift)
    move.probe,g.probe=g.probe,spawn
    if not move.probe then m.move=nil end
    return to
end

function ground.used(g,pos,dir)
    g.placed = true
    if dir then g.searched=0 end
    if dir and not g.side then g.side = dir end
    g.recent[#g.recent+1]={pos=pos,time=g.now}
end

return ground
