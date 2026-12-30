local waves = require("waves")
local hud = {}
local amber,white,grey,red = 0xFFCD69FF,0xFFFFFFFF,0xA4A7ABFF,0xDF302AFF
local function bar(x,y,n,w)
    ui.rect(x,y,w,0.008,0x100D0CE0)
    if n>0 then ui.rect(x,y,w*math.min(n,1),0.008,amber) end
end
local function clock(t) return string.format("%02d:%02d",t//60,t%60) end
local function count(n,word) return n.." "..word..(if n==1 then "" else "s") end

local widths,previous,panelWidths = {},{},{}
local function textWidth(s: string)
    local _,thin = s:gsub("[ ilIjft1.,:']","")
    local _,wide = s:gsub("[A-Z0-9mw%%]","")
    local _,broad = s:gsub("[WMm%%]","")
    return math.max(1,#s*0.91-thin*0.4+wide*0.21+broad*0.39)
end

local function playerName(s,limit)
    local quote = s:find('"') or s:find("[.!?:] ") or s:find("[.!?:]$") or s:find(" %S+ ")
    if quote then
        s=s:gsub('"',"'")
        if limit then limit-=textWidth('""') end
    end
    if limit and textWidth(s)>limit then
        repeat s=s:sub(1,-2) until textWidth(s)+1.53<=limit
        s..="..."
    end
    return if quote then '"'..s..'"' else s
end

local function measure(limit,lines,left)
    local width,height = 0,0
    local cache = if left then {} else widths
    for i=1,#lines do
        local line = lines[i]
        local s: string = line[1]
        local units = if left then panelWidths[s] else previous[s]
        if not units then units=textWidth(s) end
        cache[s]=units
        line[2] = math.min(line[2],math.floor((limit-0.022)*640/units))
        width = math.max(width,units*line[2]/640)
        line.style={size=line[2]/480,color=line[3] or white,align=if left then "left" else "center"}
        line.step=(line[2]*1.45+1)/480
        height+=line.step
    end
    if left then panelWidths=cache end
    return {width=width,height=height}
end

local function block(x,y,limit,lines,left,progress)
    local layout = lines.layout or measure(limit,lines,left)
    lines.layout=layout
    local width,height = layout.width,layout.height
    if progress and width<0.13 then width=0.13 end
    local edge = if left then x else x-width/2
    ui.rect(edge-0.011,y-0.009,width+0.022,height+(if progress then 0.032 else 0.016),0x0B0D10B4)
    for i=1,#lines do
        local line=lines[i]
        ui.text(x,y,line[1],line.style)
        y+=line.step
    end
    if progress then bar(edge,y+0.004,progress,width) end
end

local function offers(r,p,s,name)
    if r.age<1.5 then block(0.554,0.228,0.4,{{"Wave "..r.wave.." clear",14,amber}}) end
    block(0.554,0.334,0.062,{{tostring(math.max(0,math.ceil(r.deadline-r.time))),13,amber}})
    local waiting
    if p.choice~=0 then
        for id=1,25 do
            local friend = r.people[id]
            if friend and friend.choice==0 then waiting=name(id); break end
        end
    end
    local cards = s.cards
    if not cards or cards.wave~=r.wave or cards.gift~=p.offer or cards.choice~=p.choice or cards.waiting~=waiting then
        cards={wave=r.wave,gift=p.offer,choice=p.choice,waiting=waiting}
        for i,offer in {waves.supplies[r.wave],waves.gifts[p.offer]} do
            local selected = p.choice==i
            local dim = p.choice~=0 and not selected
            local colour = if dim then grey else white
            local lines = {
                {if i==1 then "USE" else "KICK",13,if dim then grey else amber},
                {offer[1],12,colour},
                {offer[2],10,colour},
            }
            if selected then
                table.insert(lines,{"Chosen",10,amber})
                if waiting then table.insert(lines,{"Waiting for "..playerName(waiting,if i==1 then 11 else 18),9}) end
            end
            cards[i]=lines
        end
        s.cards=cards
    end
    if cards[1] then block(0.418,0.303,0.204,cards[1]) end
    if cards[2] then block(0.718,0.303,0.26,cards[2]) end
end

local function result(r,s,name)
    if not waves[r.wave] or not r.people[1] then return end
    local solo = r.size==1
    local title = if r.phase=="won" then "All ten waves clear" else (if solo then "You" else "Your team").." fell in wave "..r.wave
    local total = r.cleared.." cleared    "..clock(r.time).."    "..count(r.score,"point")
    if solo then total ..= "    "..count(r.people[1].kills,"kill") end
    local lines = {{title,17,amber}}
    if r.phase~="won" then table.insert(lines,{waves[r.wave][1],12}) end
    table.insert(lines,{total,11})
    local old = s.previous
    if s.newBest then table.insert(lines,{"New best",12,amber})
    elseif old then table.insert(lines,{"Best: "..old.wave.." cleared, "..count(old.score,"point"),11}) end
    if not solo then
        local first = 1
        if #s.order>8 then
            first = 1+8*(math.floor((s.resultTime or 0)/4)%math.ceil(#s.order/8))
            table.insert(lines,{first.."-"..math.min(first+7,#s.order).." of "..#s.order,10,amber})
        end
        for i=first,math.min(first+7,#s.order) do
            local id=s.order[i]
            local p = r.people[id]
            if not p then continue end
            table.insert(lines,{playerName(p.name or name(id)).."    "..count(p.kills,"kill").."    "..count(p.points,"point").."    "..count(p.downs,"down"),10})
        end
    end
    block(0.46,0.19,0.74,lines)
end

function hud.draw(r,s,own)
    previous,widths=widths,previous
    table.clear(widths)
    local p = r.people[s.me]
    local function name(id) return s.names[id] or "Player "..id end
    if r.phase=="count" then
        local lines = {{tostring(math.max(1,math.ceil(3-r.age))),26,amber}}
        if r.best_score and r.best_score>0 then
            table.insert(lines,{"Best   "..r.best_wave.." cleared   "..r.best_score.." points   "..clock(r.best_seconds or 0),11})
        end
        block(0.47,0.29,0.7,lines)
    elseif r.phase=="wave" or r.phase=="break" then
        local w = waves[r.wave]
        if not w or not p then return end
        local intro = r.phase=="wave" and r.age<3
        local gifts = if r.phase=="break" or r.age<5 or own.down then p.gifts else ""
        local width = if r.phase=="break" then 0.294 else 0.318
        local combo = r.combo>0 and r.chain>1
        local panel = s.panel
        local down = 0
        for id,friend in r.people do
            if id~=s.me and friend.down then
                down+=1
                if panel and panel.fallen[id]~=name(id) then panel=nil end
            end
        end
        local second = r.time//1
        local chain = if combo then r.chain else 0
        if not panel or panel.down~=down or panel.second~=second or panel.wave~=r.wave or panel.left~=r.left
            or panel.score~=r.score or panel.chain~=chain or panel.intro~=intro or panel.gifts~=gifts or panel.width~=width then
            local lines,fallen = {},{}
            if not intro then table.insert(lines,{r.wave.."/10 "..w[1],if r.phase=="break" then 11 else 12}) end
            table.insert(lines,{r.left.." left   "..clock(second),11})
            table.insert(lines,{tostring(r.score)..(if combo then "   x"..(0.75+r.chain/4) else ""),11,amber})
            local rows = down+#(gifts :: string)
            local size = if rows>15 then 7 elseif rows>13 then 8 else 9
            local shown = 0
            for id,friend in r.people do
                if id~=s.me and friend.down then
                    fallen[id]=name(id)
                    if shown>=6 and down>7 then continue end
                    shown+=1
                    table.insert(lines,{playerName(fallen[id],16).." is down",size,red})
                end
            end
            if shown<down then table.insert(lines,{(down-shown).." more down",size,red}) end
            for i=1,#(gifts :: string) do table.insert(lines,{waves.gifts[gifts:sub(i,i)][1],size}) end
            lines.layout=measure(width,lines,true)
            panel={second=second,wave=r.wave,left=r.left,score=r.score,chain=chain,intro=intro,gifts=gifts,width=width,
                down=down,fallen=fallen,lines=lines}
            s.panel=panel
        end
        block(0.03,0.202,width,panel.lines,true,if combo then r.combo/5 else nil)
        if r.phase=="break" then offers(r,p,s,name)
        elseif intro then block(0.56,0.278,0.56,{{r.wave.."/10 "..w[1],18,amber},{w[2],11}}) end
        if (r.boss or 0)>0 then bar(0.32,0.19,r.boss/100,0.36) end
        local helpY = if r.blocked>0 then 0.57 else 0.643
        if own.down then
            ui.rect(0,0,1,0.006,red)
            ui.rect(0,0.994,1,0.006,red)
            ui.rect(0,0,0.006,1,red)
            ui.rect(0.994,0,0.006,1,red)
            local help = if own.dead then "Press FIRE to return" elseif p.helper>0 then playerName(name(p.helper)).." is helping you"
                elseif p.gifts:find("W") then "Second wind" else "Waiting for help"
            block(0.59,helpY,0.50,{{help,13}},false,p.progress)
        else
            for id,friend in r.people do
                if friend.helper==s.me then
                    block(0.59,helpY,0.50,{{"Helping "..playerName(name(id)),13}},false,friend.progress)
                    break
                end
            end
        end
        if r.blocked>0 then
            local text = if r.blocked==2 then "This map is full. Pick up what is lying about." else "They cannot reach you here. Walk on."
            block(0.46,0.656,0.74,{{text,13}})
        end
        for _,m in s.marks do
            if not m.show then continue end
            local x,y=ui.project(m.pos+vector.create(0,100,0))
            if x and y then ui.rect(math.clamp(x,0.02,0.82),math.clamp(y,0.21,0.71),0.009,0.012,amber)
            else block(if m.turn=="<" then (if panel.lines.layout.height>0.33 then 0.37 else 0.03) else 0.82,0.575,0.06,{{m.turn,15,amber}}) end
        end
    else
        if r.phase~="ready" and s.order then result(r,s,name) end
        local prompt = if s.host then s.prompt else "Waiting for the host"
        if prompt then block(0.46,0.656,0.74,{{prompt,13}},false,if s.hold>0 then s.hold else nil) end
    end
    for _,n in s.pops do
        local x,y=ui.project(n.pos+vector.create(0,80+100*n.age,0))
        if x and y and x>0.07 and x<0.78 and y>0.22 and y<0.7 then block(x,y,0.13,{{"+"..n.points,10,amber}}) end
    end
end

return hud
