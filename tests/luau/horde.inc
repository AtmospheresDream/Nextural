static const char horde_rules[] =
    "local run,life = require('run'),require('life')\n"
    "local function new(n)\n"
    " local r=run.new(9) for id=1,n do run.join(r,id) end\n"
    " run.start(r) run.step(r,3,{}) return r end\n"
    "local r=new(2) local p=r.people[2]\n"
    "assert(not run.down(r,2,8,1,0) and not run.down(r,2,9,2,0))\n"
    "assert(run.down(r,2,9,1,0) and not run.down(r,2,9,1,0))\n"
    "assert(run.multiplier(r,p,1,1,0,true)==0.5)\n"
    "run.step(r,2,{[2]=1}) assert(p.progress>0 and p.down)\n"
    "local saved=p.progress run.step(r,0.1,{[2]=false}) assert(p.progress==saved and p.helper==1)\n"
    "run.step(r,0.1,{}) assert(p.progress==0)\n"
    "run.step(r,2.9,{[2]=1}) assert(p.down) run.step(r,0.11,{[2]=1}) assert(not p.down)\n"
    "assert(not run.down(r,2,9,1,1)) run.step(r,2,{}) assert(run.down(r,2,9,1,1))\n"
    "r.people[1].gifts='M' run.step(r,1.5,{[2]=1}) assert(not p.down and p.ups==2)\n"
    "r=new(2) run.down(r,1,9,1,0) run.down(r,2,9,1,0) run.step(r,0.1,{}) assert(r.phase=='wave') run.step(r,0.1,{}) assert(r.phase=='over')\n"
    "r=new(2) r.left=1 r.live=1 run.down(r,1,9,1,0) run.down(r,2,9,1,0) run.step(r,0.1,{})\n"
    "assert(r.phase=='wave') run.kill(r,1,170) run.step(r,0.1,{}) assert(r.cleared==1 and r.phase=='break' and r.score==170)\n"
    "r=new(2) p=r.people[2] p.gifts='W' run.down(r,1,9,1,0) run.down(r,2,9,1,0)\n"
    "run.step(r,2.99,{}) assert(r.phase=='wave' and p.down) run.step(r,0.02,{})\n"
    "assert(not p.down and p.gifts=='') run.leave(r,1) assert(r.count==1)\n"
    "r.wave=6 run.join(r,1) assert(r.people[1].seat>p.seat and r.people[1].joined==6 and r.people[1].downs==0)\n"
    "run.down(r,1,9,6,0) r.left=0 run.step(r,0.1,{}) assert(not r.people[1].down)\n"
    "assert(not run.choose(r,2,9,6,1)) run.step(r,1,{})\n"
    "assert(not run.choose(r,2,8,6,1) and not run.choose(r,2,9,7,1) and not run.choose(r,3,9,6,1))\n"
    "for _,x in {0,3,-1,1.5,'2',false} do assert(not run.choose(r,2,9,6,x)) end\n"
    "assert(run.choose(r,2,9,6,2) and not run.choose(r,2,9,6,1) and p.gifts==p.offer)\n"
    "run.step(r,4,{}) assert(r.phase=='break') run.step(r,7,{}) assert(r.wave==7 and r.people[1].lastSide==1)\n"
    "p.gifts='CFBRK' assert(run.multiplier(r,p,380,90,0.1,true)==1.4)\n"
    "for i=1,6 do assert(run.kill(r,2,100)==math.min(200,75+25*i)) end\n"
    "assert(r.score==950 and p.blood==7) run.step(r,5,{}) assert(r.combo==0 and run.kill(r,2,100)==100)\n"
    "assert(run.kill(r,2,170)==213)\n"
    "local best={wave=7,score=300} assert(run.better(best,8,1) and run.better(best,7,301))\n"
    "assert(not run.better(best,7,300) and not run.better(best,6,999))\n"
    "for skill,scale in {[0]=0.5,0.8,1,1,1,1.3,1,1.3} do\n"
    " local s={} assert(life.hit(s,100,90/scale,skill)==nil)\n"
    " assert(life.hit(s,100,110/scale,skill)==99/scale and life.hit(s,100,3,skill)==false)\n"
    " assert(not life.step(s,100,0.1)) life.hit(s,100,110/scale,skill) assert(not life.step(s,70.3,0.1))\n"
    " life.hit(s,100,400/scale,skill) assert(life.step(s,70.3,0.1)) life.up(s)\n"
    " assert(life.hit(s,60,999,skill)==false) life.step(s,60,2)\n"
    " life.hit(s,40,45/scale,skill) assert(not life.step(s,12.7,0.1))\n"
    " life.hit(s,40,80/scale,skill) assert(not life.step(s,31.81,0.1))\n"
    " life.hit(s,40,80/scale,skill) assert(life.step(s,12.7,0.1))\n"
    " s={} assert(life.hit(s,3,10,skill)==false and s.down) end\n"
    "print('rules passed')\n";

static const char horde_waves[] =
    "local run=require('run')\n"
    "local function start(n,w)\n"
    " local r=run.new(1) for id=1,n do run.join(r,id) end\n"
    " r.wave=w-1 run.start(r) run.step(r,3,{}) return r end\n"
    "local draws={ [4]={{'DDDJ','JJJ'},{'RDDDJ','RJJJJ'}},[5]={{'DDDDB','BBBB'},{'DDDDDBB','BBBBBB'}},\n"
    " [7]={{'LJJ','LLL'},{'LLJJJ','LLLLL'}},[8]={{'MJDD','MMB'},{'MMJJDDD','MMMBB'}} }\n"
    "for w,both in draws do for n,choices in both do\n"
    " local seen={} for i=1,32 do local r=start(n,w) seen[r.groups[4]]=true end\n"
    " assert(seen[choices[1]] and seen[choices[2]]) end end\n"
    "local function group(r,str) for i=1,#str do assert(run.next(r)==str:sub(i,i)) run.advance(r) end end\n"
    "local r=start(2,7) group(r,'LLBBB') run.step(r,4,{}) assert(not run.next(r))\n"
    "run.kill(r,nil,0) assert(not run.next(r)) run.kill(r,nil,0) group(r,'LLJJ')\n"
    "for i=1,4 do run.kill(r,nil,0) end run.step(r,2.99,{}) assert(not run.next(r))\n"
    "run.step(r,0.02,{}) group(r,'LLLBB') assert(r.live==8)\n"
    "r=start(1,1) group(r,'BB') run.step(r,3,{}) group(r,'BB') run.step(r,3,{}) group(r,'BB')\n"
    "assert(r.live==6 and not run.next(r)) run.kill(r,nil,0) group(r,'B')\n"
    "r=start(1,10) group(r,'RDD') run.step(r,3,{}) group(r,'JBB') run.step(r,5,{})\n"
    "for i=1,6 do assert(not run.next(r)) run.kill(r,nil,0) end\n"
    "run.step(r,2.9,{}) assert(not run.next(r)) run.step(r,20,{}) assert(not run.replace(r,'F') and not run.replace(r,'S')) group(r,'F')\n"
    "assert(r.boss==100 and r.left==4) run.step(r,9,{}) run.bossHealth(r,0.5) assert(not run.next(r))\n"
    "run.bossHealth(r,0.499) assert(r.boss==50) group(r,'DDD') run.bossHealth(r,0) run.kill(r,nil,0)\n"
    "run.step(r,1,{}) assert(r.phase=='wave' and r.left==3 and r.boss==0)\n"
    "for i=1,3 do run.kill(r,nil,0) end run.step(r,1,{}) assert(r.phase=='won')\n"
    "r=start(2,5) local before=r.left run.replace(r,'T') run.replace(r,'J') group(r,'JJ')\n"
    "assert(r.left==before+1 and r.live==2 and r.group==2 and not r.replaced)\n"
    "r=start(1,3) run.replace(r,'M') group(r,'J') r=start(1,4) run.replace(r,'R') group(r,'B')\n"
    "print('waves passed')\n";

static const char horde_gifts[] =
    "local run=require('run')\n"
    "local function solo() local r=run.new(1) run.join(r,1) run.start(r) run.step(r,3,{})\n"
    " local p=r.people[1] assert(p.gifts=='W') p.deck={'W','M','C','L','F','R','B','P','N'} return r,p end\n"
    "local function clear(r) r.left=0 run.step(r,0.1,{}) run.step(r,1,{}) end\n"
    "local r,p=solo() run.join(r,2) assert(p.gifts=='W' and r.people[2].gifts=='')\n"
    "clear(r) assert(p.offer=='S')\n"
    "r,p=solo() assert(run.down(r,1,1,1,0)) run.step(r,3,{}) assert(not p.down and p.gifts=='')\n"
    "clear(r) assert(p.offer=='W' and run.choose(r,1,1,1,2) and p.gifts=='W')\n"
    "r,p=solo() for i=1,9 do clear(r)\n"
    " local gift=({'S','C','L','F','R','B','P','N','K'})[i] assert(p.offer==gift)\n"
    " assert(run.choose(r,1,1,i,2)==(gift~='')) run.step(r,11,{}) end\n"
    "assert(p.gifts=='WSCLFRBPNK')\n"
    "r,p=solo() run.join(r,2) clear(r) assert(run.choose(r,1,1,1,1) and run.choose(r,2,1,1,2))\n"
    "run.step(r,3.99,{}) assert(r.phase=='break') run.step(r,0.01,{}) assert(r.wave==2)\n"
    "print('gifts passed')\n";

static const char horde_decks[] =
    "local run=require('run') local r=run.new(1) run.join(r,1) local p=r.people[1] local d=p.deck\n"
    "assert(#d==9 and table.find(d,'N')) local count=0\n"
    "local function permute(i) if i<9 then for j=i,9 do d[i],d[j]=d[j],d[i] permute(i+1) d[i],d[j]=d[j],d[i] end return end\n"
    " p.gifts='W' for wave=1,9 do r.wave=wave local gift=run.offer(r,p)\n"
    " assert(gift~='' and not p.gifts:find(gift)) p.gifts..=gift end count+=1 end\n"
    "permute(1) assert(count==362880) print('decks passed')\n";

static const char horde_ground[] =
    "local ground=require('ground') local v=vector.create\n"
    "local views={{pos=v(0,80,0),eye=v(0,141,0),dir=v(0,0,-1)}}\n"
    "local rays,open=0,false\n"
    "local function room(which)\n"
    " local function ray(a,b) rays+=1 assert(rays<=24)\n"
    "  if which==2 and (a.x-400)*(b.x-400)<0 and (not open or math.abs(a.z)>160) then return a end\n"
    "  if which==3 and a.x>=380 and a.x<=420 then return nil end\n"
    "  local h=if which==3 then math.max(0,math.floor(-b.x/160))*32 else 0\n"
    "  if a.y>h and b.y<=h then return v(b.x,h,b.z) end return nil end\n"
    " local g=ground.new(ray)\n"
    " repeat rays=0 ground.begin(g,0.016,views) ground.scan(g) until not g.work\n"
    " assert(#g.spots>4) return g end\n"
    "local g=room(1) assert(g.frog)\n"
    "local good,old=g.ray,g.spots g.ray=function() error('lost search') end\n"
    "ground.begin(g,6,views) ground.scan(g) assert(g.spots==old and not g.work)\n"
    "g.ray=good ground.begin(g,0.01,views) assert(g.work) rays=0 ground.scan(g) assert(rays==24)\n"
    "local dead=coroutine.create(function() end) coroutine.resume(dead) g.work=dead\n"
    "ground.begin(g,0.01,views) assert(g.work and g.work~=dead and g.spots==old)\n"
    "for i=1,100 do rays=0 ground.begin(g,0.02,views) assert(not ground.pick(g,nil,0)) end\n"
    "g.side=v(0,0,-1) local n=0 for i=1,100 do rays=0 ground.begin(g,0.02,views) local p=ground.pick(g,nil,3)\n"
    " if p then assert(p.z>0 and vector.magnitude(p-views[1].pos)>900) n+=1 end end assert(n>0)\n"
    "views[2]={pos=views[1].pos,eye=views[1].eye,dir=v(0,0,1)}\n"
    "for i=1,40 do rays=0 ground.begin(g,0.02,views) assert(not ground.pick(g,320,4.99)) end\n"
    "local function spot(x,z) local p=v(x,0,z) return {pos=p,via=p,walk=vector.magnitude(p),room=320} end\n"
    "g.cursor=1 g.spots={spot(700,0),spot(800,0),spot(1200,0),spot(0,-1500),spot(0,1500)}\n"
    "rays=0 ground.begin(g,0.1,views) assert(ground.pick(g,320,5)==v(1200,80,0))\n"
    "g.spots[6]=spot(1600,0) g.ray=function(a,b) if a.x~=1600 then return good(a,b) end end\n"
    "rays=0 ground.begin(g,0.1,views) assert(ground.pick(g,320,5)==v(1200,80,0)) g.ray=good\n"
    "g.cursor=1 g.spots={spot(700,0),spot(900,1200),spot(900,-1200)} assert(not ground.pick(g,320,5))\n"
    "views[2]=nil g.spots={spot(0,-1100),spot(0,-1400)} rays=0 ground.begin(g,0.1,views)\n"
    "assert(not ground.pick(g,nil,9.99) and ground.pick(g,nil,10).z==-1400)\n"
    "g.spots={spot(0,-800)} assert(not ground.pick(g,nil,13.99) and ground.pick(g,nil,14).z==-800)\n"
    "g.spots={spot(0,-600)} assert(not ground.pick(g,nil,15))\n"
    "g=room(1) views[1].pos=v(0,-432,0) views[1].eye=v(0,-371,0)\n"
    "g.ray=function(a,b) rays+=1 assert(rays<=40) if a.y>-512 and b.y<=-512 then return v(b.x,-512,b.z) end end\n"
    "local fresh for i=1,720 do rays=0 ground.begin(g,1/60,views) fresh=ground.pick(g,nil,14)\n"
    " if fresh then break end ground.scan(g) end\n"
    "assert(fresh and fresh.y==-432,'wave resumes on the lower floor')\n"
    "views[1].pos=v(0,80,0) views[1].eye=v(0,141,0)\n"
    "g=room(2) for _,s in g.spots do assert(s.pos.x<400) end\n"
    "open=true local old=g.spots repeat rays=0 ground.begin(g,6,views) ground.scan(g)\n"
    " if g.work then assert(old==g.spots) end until not g.work\n"
    "local far=false for _,s in g.spots do if s.pos.x>400 then far=true end end assert(far)\n"
    "g=room(3) local high=false for _,s in g.spots do assert(s.pos.x<400) if s.pos.y>100 then high=true end end\n"
    "assert(high) views[1].pos=v(0,217,0) views[1].eye=v(0,278,0)\n"
    "g=ground.new(function(a,b) rays+=1 assert(rays<=24) local h=if b.x==0 and b.z==0 then 137 else 0\n"
    " if a.y>h and b.y<=h then return v(b.x,h,b.z) end end)\n"
    "repeat rays=0 ground.begin(g,0.016,views) ground.scan(g) until not g.work\n"
    "rays=0 ground.begin(g,0.016,views) assert(#g.spots==0 and #g.lower>=8 and ground.pick(g,nil,14))\n"
    "g.spots={spot(0,-960)} g.cursor=1 assert(ground.pick(g,nil,14).z==-960)\n"
    "local checked={} for i=2,25 do views[i]=views[1] end\n"
    "g=ground.new(function(a,b,id) rays+=1 assert(rays<=40)\n"
    " if id and a.x==0 and b.x==800 then checked[id]=true return a end\n"
    " if a.y>0 and b.y<=0 then return v(b.x,0,b.z) end end)\n"
    "for i=1,25 do views[i]={pos=v(0,80,0),eye=v(0,141,0),dir=v(1,0,0)} end\n"
    "g.spots={spot(800,0)} local result\n"
    "for i=1,3 do rays=0 ground.begin(g,1/60,views) result=ground.pick(g,320,0) end\n"
    "assert(result==v(800,80,0)) for i=1,25 do assert(checked[i]) end print('ground passed')\n";

static struct {
    int team, attempts, count, wakes, shotguns, shells, frogs, suckers, ceiling, apart;
    int wave, won, seen, invalid, per_wave[11], hits;
    double score;
    int result, previous, full, cover, moves, best, boss, half, boxes, healed;
    int payments, max_payments, title, clear, plates, solo_row, winner, runner_up;
    int ticks, scans, last_scan, urgent, blocked, left, wave_tick, timed;
    int cut, delay, gifts, cleanups, searched, missed, edges, id, read, subguns;
    int pool_full, rows, row_tick, reject;
    char vars[26][NX_NET_STR_MAX+1];
} horde;

enum { CUT_SEARCH = 1, CUT_SPAWN, CUT_GIVE, CUT_WAKE, CUT_SEND, CUT_CLEANUP };

static void horde_interrupt(int where)
{
    if (horde.cut == where) {
        horde.cut = 0;
        horde.delay = 2;
    }
}

static uint64_t horde_clock(void *c)
{
    if (horde.delay) {
        horde.delay--;
        G.fake_now += 25000;
        G.fake_ran += 25000;
    }
    return fake_clock(c);
}

static int horde_send(void *c, int mod, int slot, int to, uint32_t peer, const nx_net_value *v, size_t n)
{
    if (slot == 3) {
        horde.gifts++;
        horde_interrupt(CUT_SEND);
    }
    return n_send(c, mod, slot, to, peer, v, n);
}

static size_t horde_find(void *c, const char *kind, nx_game_ent *out, size_t cap)
{
    CHECK(!G.alone && !G.joined && !strcmp(kind, "player"), "only host scans for players");
    CHECK(!horde.scans || horde.ticks-horde.last_scan >= 10 || horde.urgent, "at most one scan per second");
    horde.scans++;
    horde.last_scan = horde.ticks;
    size_t total = g_find(c, kind, out, cap), kept = 0;
    for (size_t i = 0; i < total; i++)
        if (G.ents[out[i].index].alive)
            out[kept++] = out[i];
    return kept;
}

static int horde_kind(void *c, const char *kind)
{
    (void)c;
    return !strncmp(kind, "beast_", 6);
}

static int horde_spawn(void *c, const char *kind, const float pos[3], const float ori[3],
                       nx_game_ent *out)
{
    if (!horde.attempts++ || horde.pool_full)
        return 0;
    if (!g_spawn(c, kind, pos, ori, out))
        return 0;
    horde_interrupt(CUT_SPAWN);
    horde.count++;
    double first = hypot(hypot(pos[0]-1, pos[1]-2), pos[2]-3);
    horde.seen += 3-pos[2] >= first*0.57357644;
    if (horde.apart) {
        double second = hypot(hypot(pos[0]-540, pos[1]-141), pos[2]+160);
        horde.seen += pos[2]+160 >= second*0.57357644;
        if (horde.wave && !horde.per_wave[horde.wave]) {
            CHECK(horde.ticks-horde.wave_tick == 50, "first arrival at five seconds in the open hall");
            if (horde.wave == 5)
                CHECK(!strcmp(kind, "beast_bloop"), "wave five opens with the tank");
        }
    } else if (horde.team > 1)
        horde.seen += -pos[2] >= hypot(hypot(pos[0], pos[1]-141), pos[2])*0.57357644;
    horde.frogs += !strcmp(kind, "beast_frogboss");
    horde.suckers += !strcmp(kind, "beast_brainsuckerboss");
    G.ents[out->index].hp = 200;
    return 1;
}

static int horde_give(void *c, const char *kind, nx_game_ent *out)
{
    horde.subguns += !strcmp(kind, "gun_subgun");
    horde.shotguns += !strcmp(kind, "gun_shotgun");
    horde.shells += !strcmp(kind, "ammo_shell");
    if (!g_give(c, kind, out))
        return 0;
    horde_interrupt(CUT_GIVE);
    if (!G.dispatch_spawn)
        horde.missed++;
    horde.payments++;
    if (!strcmp(kind, "item_hp")) {
        horde.hits++;
        G.ents[1].hp += 20;
    }
    return 1;
}

static int horde_order(void *c, const nx_game_order *o)
{
    (void)c;
    if (o->what == NX_GAME_KILL) {
        horde.cleanups++;
        G.ents[o->ent.index].alive = 0;
        horde_interrupt(CUT_CLEANUP);
    }
    if (o->what == NX_GAME_HURT)
        horde_interrupt(CUT_WAKE);
    if (o->what == NX_GAME_HURT && fabs(o->value[0] - 0.1) < 0.001 && o->source.index >= 1 &&
        o->source.index <= (uint32_t)horde.team)
        horde.wakes++;
    return 1;
}

static int horde_ray(void *c, const float a[3], const float b[3], uint32_t ignore,
                     float hit[3], nx_game_ent *ent)
{
    (void)c;
    (void)ignore;
    (void)ent;
    if (a[1] == 252 || (a[1] == 80 && b[1] == -240))
        horde.searched = 1;
    horde_interrupt(CUT_SEARCH);
    G.rays++;
    if (horde.blocked)
        return 0;
    if (horde.cover && (a[1] == 2 || a[1] == 8) && b[0]*b[0]+b[2]*b[2] > 450*450) {
        for (int i = 0; i < 3; i++)
            hit[i] = (a[i]+b[i])*0.5f;
        return 1;
    }
    if (a[1] > 0 && b[1] <= 0)
        hit[1] = 0;
    else if (horde.ceiling && a[1] < horde.ceiling && b[1] >= horde.ceiling)
        hit[1] = (float)horde.ceiling;
    else
        return 0;
    hit[0] = b[0];
    hit[2] = b[2];
    return 1;
}

static int horde_move(void *c, uint32_t i, const float pos[3])
{
    if (i != 1) {
        float d = hypotf(pos[0], pos[2]);
        CHECK(horde.cover && d >= 500 && d <= 1100, "lost monster moves only to nearby cover");
        horde.moves++;
    }
    return g_ent_set_pos(c, i, pos);
}

static int horde_bounds(void *c, float lo[3], float hi[3])
{
    (void)c;
    for (int i = 0; i < 3; i++) {
        lo[i] = -4096;
        hi[i] = 4096;
    }
    return 1;
}

static int horde_skill(void *c, const char **name, int *id)
{
    (void)c;
    *name = "warrior";
    *id = 2;
    return 1;
}

static int horde_peer(void *c, nx_game_ent e)
{
    (void)c;
    return G.alone || e.index > (unsigned)horde.team ? 0 : (int)e.index;
}

static int horde_self(void *c, uint32_t *id)
{
    (void)c;
    *id = G.joined ? 2 : 1;
    return 1;
}

static size_t horde_peers(void *c, nx_net_peer *out, size_t cap)
{
    (void)c;
    size_t i;
    for (i = 0; i < (size_t)horde.team && i < cap; i++)
        out[i] = (nx_net_peer){.id = (uint32_t)i + 1, .name = "Sam"};
    return i;
}

static int horde_var(int mod, const char *name, const nx_net_value *in, nx_net_value *out)
{
    (void)mod;
    int i = !strcmp(name, "state") ? 0 : !strncmp(name, "row", 3) ? atoi(name + 3) : -1;
    CHECK(i >= 0 && i <= 25, "all synced values");
    if (i < 0 || i > 25)
        return 0;
    char *data = horde.vars[i];
    if (!in) {
        horde.read++;
        if (!*data)
            return 0;
        out->type = NX_NET_STR;
        out->as.s.p = data;
        out->as.s.len = strlen(data);
        return 1;
    }
    CHECK(in->type == NX_NET_STR && in->as.s.len <= NX_NET_STR_MAX, "sync string fits");
    if (in->type != NX_NET_STR || in->as.s.len > NX_NET_STR_MAX)
        return 0;
    if (i) {
        horde.row_tick = horde.ticks;
        horde.rows++;
        if (i == horde.reject)
            return 0;
    } else
        CHECK(!horde.rows || horde.row_tick != horde.ticks, "snapshot precedes rows");
    memcpy(data, in->as.s.p, in->as.s.len);
    data[in->as.s.len] = 0;
    if (!i) {
        char phase[12];
        int wave, boxes, boss;
        int fields = sscanf(data, "%d,%11[^,],%*[^,],%d,%*d,%*d,%d,%*d,%*d,%*d,%*d,%d,%lf,%d", &horde.id,
                            phase, &wave, &boxes, &horde.left, &horde.score, &boss);
        CHECK(fields == 7, "complete run snapshot");
        if (fields != 7)
            return 0;
        if (wave != horde.wave)
            horde.wave_tick = horde.ticks;
        horde.wave = wave;
        horde.won = !strcmp(phase, "won");
        if (boxes > horde.boxes)
            horde.boxes = boxes;
        CHECK(boss>=0 && boss<=100 && !(boss%2), "boss health in two per cent steps");
        horde.boss+=boss==100;
        horde.half+=boss==50;
    }
    *out = *in;
    return 1;
}

static struct {
    char text[64];
    float x, y, size;
    uint32_t colour;
} horde_lines[32];
static int horde_line_count;

static void horde_text(void *c, float x, float y, const char *s, size_t len, float size,
                       uint32_t colour, int align)
{
    g_ui_text(c, x, y, s, len, size, colour, align);
    if (horde_line_count < 32) {
        int i = horde_line_count++;
        snprintf(horde_lines[i].text, sizeof horde_lines[i].text, "%.*s", (int)len, s);
        horde_lines[i].x = x;
        horde_lines[i].y = y;
        horde_lines[i].size = size;
        horde_lines[i].colour = colour;
    }
    horde.full += len >= 19 && !memcmp(s, "This map is full of", 19);
    horde.result += len == 18 && !memcmp(s, "You fell in wave 1", len);
    horde.best += len == 8 && !memcmp(s, "New best", len) && colour == 0xFFCD69FF;
    horde.previous += len >= 16 && !memcmp(s, "Best: 10 cleared", 16);
    horde.title += len == 16 && !memcmp(s, "1/10 Knock twice", len) && y >= 0.26f && y <= 0.31f;
    horde.clear += len == 12 && !memcmp(s, "Wave 1 clear", len);
    if (G.joined && len > 20) {
        if (len == 42 && !memcmp(s, "Player 2    1 kill    500 points    1 down", len))
            horde.winner++;
        if (!memcmp(s, "Player 1    2 kills", 19) && horde.winner)
            horde.runner_up++;
    }
    horde.solo_row += horde.team == 1 && len >= 8 && !memcmp(s, "Player 1", 8);
    if (x > 0.86f || y < 0.16f || y+1.42f*size > 0.75f)
        horde.invalid++;
}

static void horde_rect(void *c, float x, float y, float w, float h, uint32_t colour)
{
    (void)c;
    horde.plates += colour == 0x0B0D10B4;
    if (colour==0xDF302AFF) {
        if (w==1 && h==0.006f && x==0)
            horde.edges |= y==0 ? 1 : y==0.994f ? 2 : 0;
        if (h==1 && w==0.006f && y==0)
            horde.edges |= x==0 ? 4 : x==0.994f ? 8 : 0;
        return;
    }
    if (x < 0 || y < 0.16f || x+w > 0.86f || y+h > 0.75f)
        horde.invalid++;
}

static char horde_code[7][32768];

static int horde_files(void)
{
    const char *modules[] = {"main", "run", "ground", "life", "waves", "hud", "state"};
    for (size_t i = 0; i < 7; i++) {
        char path[128];
        snprintf(path, sizeof path, "examples/horde_coop/scripts/%s.luau", modules[i]);
        FILE *f = fopen(path, "rb");
        if (!f)
            return 0;
        size_t len = fread(horde_code[i], 1, sizeof horde_code[i], f);
        fclose(f);
        if (!len || len == sizeof horde_code[i])
            return 0;
        horde_code[i][len] = 0;
    }
    return 1;
}

static void horde_start(int team, const char *script)
{
    reset();
    memset(&horde, 0, sizeof horde);
    horde.team = team;
    G.alone = team == 1;
    G.joined = team == 0;
    G.dispatch_spawn = G.in_map = 1;
    for (int i = 0; i < (team ? team : 1); i++) {
        uint32_t player = new_ent("player");
        G.ents[player].pos[1] = 80;
        G.ents[player].hp = 100;
    }
    const char *paths[] = {"scripts/main.luau", "scripts/run.luau", "scripts/ground.luau",
                           "scripts/life.luau", "scripts/waves.luau", "scripts/hud.luau", "scripts/state.luau"};
    for (int i = 0; i < 7; i++)
        add_file(0, paths[i], i == 0 && script ? script : horde_code[i]);
    nx_game_api game = fake_game;
    game.missing_events = 0;
    game.find = horde_find;
    game.ent_peer = horde_peer;
    game.ent_order = horde_order;
    game.ent_set_pos = horde_move;
    game.kind_registered = horde_kind;
    game.map_bounds = horde_bounds;
    game.spawn = horde_spawn;
    game.player_view = g_view;
    game.player_give = horde_give;
    game.player_set_down = g_set_down;
    game.skill = horde_skill;
    game.raycast = horde_ray;
    game.ui_text = horde_text;
    game.ui_rect = horde_rect;
    game.ui_project = g_project;
    nx_luau_net_api net = fake_net;
    net.send = horde_send;
    net.self = horde_self;
    net.peers = horde_peers;
    nx_luau_sync_api sync = {.var = horde_var};
    nx_luau_config cfg = {.game = &game, .net = &net, .session_seed = 42, .hash_key = 73,
                          .clock_us = horde_clock, .thread_us = fake_thread};
    nx_luau_mod_config mod = {.id = "horde_coop", .title = "Horde Co-op", .script = paths[0],
                              .net = 1, .active = 1};
    G.h = nx_luau_create(&cfg, &mod, 1);
    nx_luau_set_sync(G.h, &sync);
    nx_luau_run_main(G.h);
    CHECK(running(0), "Horde scripts started");
    ev_simple(NX_EV_MAP_START);
}

static void horde_tick(void)
{
    int count = horde.count, moves = horde.moves, scans = horde.scans, attempts = horde.attempts;
    horde.ticks++;
    G.rays = horde.payments = horde.searched = 0;
    nx_luau_tick_begin(G.h, 0.1);
    nx_luau_tick_end(G.h);
    if (scans != horde.scans)
        CHECK(horde.scans == scans+1 && horde.moves == moves && horde.attempts == attempts && G.rays < 10,
              "scan tick skips ground work, arrivals and relocations");
    if (horde.urgent)
        CHECK(horde.scans == scans+1, "immediate scan on join or stale player");
    horde.urgent = 0;
    if (count != horde.count || moves != horde.moves)
        CHECK(!horde.searched, "no ground search on arrival or relocation ticks");
    int placed = horde.payments + horde.count - count;
    if (placed > horde.max_payments)
        horde.max_payments = placed;
    CHECK(G.rays <= 64 && horde.count - count <= 2, "ray and arrival limits");
    ev_simple(NX_EV_UI_DRAW);
}

static void horde_use(int down)
{
    nx_luau_event ev = {.kind = NX_EV_INPUT, .str = "use", .flag = down};
    nx_luau_dispatch(G.h, &ev, NULL);
}

static void horde_play(int team, int minimum)
{
    horde_start(team, NULL);
    if (team == 2) {
        horde.apart = 1;
        horde.ceiling = 350;
        G.ents[2].pos[0] = 540;
        G.ents[2].pos[2] = -160;
    }
    G.ents[1].hp = team == 2 ? 250 : 1;
    horde_use(1);
    int bodies = 0, bursts = 0;
    int last = 0, ticks = 0, chain = 0, expected = 0, previous = -100, previous_wave = 0;
    while (ticks++ < 10000 && running(0) && !log_has(0, "Run won") && !log_has(0, "error")) {
        G.dispatch_spawn = !(team == 2 && horde.clear == 1);
        horde_tick();
        if (horde.wave && horde.ticks-horde.wave_tick == 250 && horde.left)
            horde.timed++;
        if (horde.count)
            horde_use(0);
        if (horde.count && !last)
            CHECK(G.ents[1].hp == (team == 2 ? 250 : 201), "start at 200 health or keep more");
        if (!horde.healed && horde.clear > 1) {
            CHECK(G.ents[1].hp >= 150, "break tops health up to 150");
            horde.healed = 1;
        }
        if (horde.count > last) {
            if (team > 1 && horde.wave >= 1 && horde.wave <= 10)
                horde.per_wave[horde.wave] += horde.count - last;
            last = horde.count;
        }
        for (uint32_t i = (uint32_t)team + 1; i < MAXENTS; i++) {
            fent *ent = &G.ents[i];
            if (!ent->gen)
                continue;
            if (!strcmp(ent->kind, "body"))
                continue;
            if (!horde_kind(NULL, ent->kind)) {
                if (team == 2 && !strcmp(ent->kind, "item_hp"))
                    continue;
                ent->gen = 0;
                continue;
            }
            if (ent->alive) {
                if (team == 2 && !strcmp(ent->kind, "beast_brainsuckerboss") && ent->hp == 200) {
                    ent->hp = 100;
                    continue;
                }
                nx_luau_event hit = {.kind = NX_EV_DAMAGE, .str = "shot", .ent = {i, ent->gen},
                                     .ent2 = {1, G.ents[1].gen}};
                double amount = 200;
                if (!strcmp(ent->kind, "beast_frogboss") || !strcmp(ent->kind, "beast_brainsuckerboss")) {
                    double divisor = team == 1 ? 1.7 : team == 2 ? 2.4 : 1 + 0.7 * (4 + sqrt(team - 4));
                    hit.str = "blast";
                    nx_luau_dispatch(G.h, &hit, &amount);
                    CHECK(fabs(amount - 200 / divisor) < 0.001, "boss takes reduced damage before the burst check");
                    hit.ent2 = (nx_game_ent){0};
                    amount = 90;
                    nx_luau_dispatch(G.h, &hit, &amount);
                    CHECK(fabs(amount - 90 / divisor) < 0.001, "uncredited hits also scale with the team");
                } else {
                    nx_luau_dispatch(G.h, &hit, &amount);
                    CHECK(amount == (bodies > 110 ? 1000000 : 200), "burst only after 110 bodies");
                    bursts += amount > 200;
                }
                ent->alive = 0;
                ent->hp = 0;
                continue;
            }
            nx_luau_event ev = {.kind = NX_EV_DEATH, .ent = {i, ent->gen}, .ent2 = {1, G.ents[1].gen}};
            if (previous_wave != horde.wave || ticks - previous >= 50)
                chain = 0;
            previous = ticks;
            previous_wave = horde.wave;
            expected += 200 + (chain > 4 ? 4 : chain) * 50;
            chain++;
            if (!horde.clear)
                G.ents[1].hp = 3;
            nx_luau_dispatch(G.h, &ev, NULL);
            nx_luau_dispatch(G.h, &ev, NULL);
            if ((team == 8 && bodies <= 110) || (team == 2 && bodies < 100)) {
                bodies++;
                strcpy(ent->kind, "body");
            } else
                ent->gen = 0;
        }
    }
    CHECK(running(0) && !log_has(0, "error") && log_has(0, "Run won"), "ten waves finished");
    int total = horde.count;
    CHECK(total >= minimum && total <= minimum+3 && horde.attempts == total + 1 && horde.wakes == total,
          "failed spawn retried, all monsters woken by a player");
    CHECK(!horde.seen && !horde.invalid && G.draws > 0, "no visible spawn or HUD over the game numbers");
    CHECK(horde.frogs == (team != 2) && horde.suckers == (team == 2), "boss fits the ceiling");
    CHECK(horde.healed && horde.max_payments <= 10 && horde.boxes <= 5, "health and placement budget");
    CHECK(horde.title && horde.clear && horde.plates && !horde.solo_row && horde.best, "wave and result HUD");
    CHECK(horde.shotguns == 1 && horde.shells == (team == 1 ? 26 : team == 2 ? 20 : team == 8 ? 10 : 7) + horde.timed,
          "cumulative shell allowance including the low ceiling boss");
    nx_luau_event shot = {.kind = NX_EV_DAMAGE, .str = "shot", .ent = {1, G.ents[1].gen}};
    double damage = 90;
    CHECK(nx_luau_dispatch(G.h, &shot, &damage), "last shot after winning does no harm");
    if (team == 2) {
        horde_tick();
        CHECK(horde.missed == 8 && horde.full, "unreported pickups still occupy places");
    }
    if (team == 8) {
        horde_use(1);
        for (int i = 0; i < 20; i++)
            horde_tick();
        CHECK(bursts && horde.full && log_count(0, "Wave 1 start") == 1, "keep 150 placements free");
    }
    if (team > 1) {
        int counts[] = {0,10,16,13,15,17,16,19,20,17,18};
        for (int i = 1; i <= 10; i++) {
            int less = counts[i]+(team <= 4 ? 2*(team-2) : 4+(int)(2*sqrt(team-4))) - horde.per_wave[i];
            CHECK(less == 0 || (i == 5 && less == 1) || (i == 8 && less == 2), "wave scales with the group");
        }
        CHECK(horde.boss && (team != 2 || horde.half), "guests get the boss bar");
        CHECK(horde.won && horde.score == expected,
              "host published result and scored each death once");
    } else {
        CHECK(!G.sends, "solo requires no message transport");
        G.ents[1].hp = 3;
        horde_use(1);
        for (int i = 0; i < 200 && horde.count == total; i++)
            horde_tick();
        CHECK(horde.count > total && horde.shotguns == 2 && G.ents[1].hp >= 200, "start again on the same map");
        horde_use(0);
        nx_luau_event end = {.kind = NX_EV_MAP_END, .str = "arena", .str2 = "death"};
        nx_luau_dispatch(G.h, &end, NULL);
        ev_simple(NX_EV_MAP_START);
        horde_tick();
        CHECK(horde.result && horde.previous, "host death preserves the run and the previous best");
        ev_simple(NX_EV_MAP_START);
        ev_simple(NX_EV_LOAD);
        for (int i = 0; i < 100; i++)
            horde_tick();
        CHECK(horde.shotguns == 2 && log_count(0, "Wave 1 start") == 2, "no gifts or wave on load");
    }
    finish();
}

static const char *horde_empty = "0,0,0,0,0,0,0,0,0,0,0,0,,C";

static void horde_packet(int i, const char *s)
{
    char name[16];
    snprintf(name, sizeof name, "row%d", i);
    CHECK(strlen(s) <= NX_NET_STR_MAX, "fixture fits a sync variable");
    strcpy(horde.vars[i], s);
    nx_net_value value = {.type = NX_NET_STR, .as.s = {s, strlen(s)}};
    nx_luau_var_changed(G.h, 0, i ? name : "state", &value);
}

static void horde_row(int i, int id, const char *phase, int wave, const char *data)
{
    char line[160];
    snprintf(line, sizeof line, "%d,%s%d,%d,%s,", id, phase, wave, i, data);
    horde_packet(i, line);
}

static void horde_snapshot(int id, const char *phase, int wave, const char *roster, int left, int time,
                           int age)
{
    char line[160];
    snprintf(line, sizeof line, "%d,%s,%s,%d,2,5,1,28200,7,10164,60,%d,15400,0,3,%d,%d,400,0,0", id, phase,
             roster, wave, left, time * 100, age);
    horde_packet(0,line);
}

static void horde_draw(void)
{
    horde_line_count = 0;
    ev_simple(NX_EV_UI_DRAW);
}

static int horde_line(const char *text)
{
    for (int i = 0; i < horde_line_count; i++)
        if (!strcmp(horde_lines[i].text, text))
            return i;
    return -1;
}

static void horde_hud(void)
{
    const char *titles[] = {"Knock twice", "At your heels", "Pinned down", "Teeth",          "Stand clear",
                            "Look up",     "Incoming",      "No cover",    "Chain reaction", "Feeding time"};
    const char *down = "0,0,1,0,0,0,0,0,0,0,0,0,,C";
    const char *up = "0,0,1,1,0,0,0,0,0,0,0,0,,C";
    horde_start(0, NULL);
    nx_luau_event join = {.kind = NX_EV_NET_JOIN, .num = 1, .str = "Theo"};
    nx_luau_dispatch(G.h, &join, NULL);
    const char *full = "0,0,0,0,0,0,0,0,0,0,0,0,CLFRBPWMSK,C";
    for (int i = 0; i < 10; i++) {
        horde_row(1, 4, "wave", i + 1, up);
        horde_row(2, 4, "wave", i + 1, full);
        horde_snapshot(4, "wave", i + 1, "12", 5, 272, 300);
        horde_draw();
        char title[48];
        snprintf(title, sizeof title, "%d/10 %s", i + 1, titles[i]);
        CHECK(horde_line(title) == 0 && horde_lines[0].x < 0.1f && lround(horde_lines[0].size * 480) == 12,
              "fixed size wave name on the left");
    }
    horde_row(1, 4, "wave", 9, up);
    horde_row(2, 4, "wave", 9, full);
    horde_snapshot(4, "wave", 9, "12", 5, 272, 299);
    horde_draw();
    CHECK(horde_line("5 left   04:32") == 0 && horde_line("9/10 Chain reaction") > 1,
          "intro omits left title");
    horde_snapshot(4, "wave", 9, "12", 5, 272, 300);
    horde_row(1, 4, "wave", 9, down);
    horde_draw();
    CHECK(horde_line("5 left   04:32") == 1 && horde_line("15400   x1.5") == 2 &&
              horde_lines[2].colour == 0xFFCD69FF && horde_line("Theo is down") == 3 &&
              horde_lines[3].colour == 0xDF302AFF && horde_line("Close quarters") == 4,
          "friend above gifts");
    for (int i = 3; i <= 8; i++)
        horde_row(i, 4, "wave", 9, down);
    horde_snapshot(4, "wave", 9, "12345678", 5, 272, 300);
    horde_draw();
    CHECK(!horde.invalid && horde_line("Close quarters") == 10, "seven fallen friends fit with all gifts");
    for (int i = 9; i <= 25; i++)
        horde_row(i, 4, "wave", 9, down);
    horde_snapshot(4, "wave", 9, "123456789ABCDEFGHIJKLMNOP", 5, 272, 300);
    horde_draw();
    CHECK(!horde.invalid && horde_line("18 more down") == 9 && horde_line("Close quarters") == 10,
          "all 25 players fit on a guest's panel");
    horde_snapshot(4, "wave", 9, "12345678", 5, 272, 300);
    horde_row(1, 4, "wave", 9, up);
    horde_draw();
    CHECK(horde_line("Theo is down") < 0 && horde_line("Close quarters") == 9,
          "rescue updates the same second");
    horde_snapshot(4, "wave", 9, "12", 5, 274, 499);
    horde_draw();
    CHECK(horde_line("Close quarters") == 3, "gifts show at wave start");
    horde_snapshot(4, "wave", 9, "12", 16, 274, 500);
    horde_draw();
    CHECK(horde_line_count == 3 && horde_line("16 left   04:34") == 1 &&
              lround(horde_lines[1].size * 480) == 11 && lround(horde_lines[2].size * 480) == 11,
          "three lines during the fight");
    horde_row(1, 4, "wave", 9, down);
    horde_draw();
    CHECK(horde_line("Theo is down") == 3 && horde_line_count == 4, "friend stays visible without gifts");
    join.str = "I left.";
    nx_luau_dispatch(G.h, &join, NULL);
    horde_draw();
    CHECK(horde_line("\"I left.\" is down") == 3, "quote a sentence in a player's name");
    join.str = "Theo";
    nx_luau_dispatch(G.h, &join, NULL);
    horde_row(1, 4, "wave", 9, up);
    horde_row(2, 4, "wave", 9, "0,0,1,0,0,0,0,0,0,0,0,0,CLFRBPWMSK,C");
    horde_tick();
    horde_draw();
    CHECK(horde_line("Close quarters") == 3, "gifts return while down");
    CHECK(horde.edges == 15, "red frame touches all four edges");
    horde_row(1, 4, "break", 9, up);
    horde_row(2, 4, "break", 9, "0,0,1,1,0,0,0,0,0,0,0,0,CLFRBPWMSK,K");
    horde_snapshot(4, "break", 9, "12", 0, 275, 600);
    horde_tick();
    horde_draw();
    CHECK(horde_line("Close quarters") == 3, "gifts return in the break");
    horde_row(2, 4, "break", 9, "0,0,0,0,0,0,1,0,0,0,0,0,,K");
    horde_draw();
    int line = horde_line("Waiting for Theo");
    CHECK(horde_line("Boss killer") > line, "guest sees the right offer after choosing the left");
    CHECK(line > 0 && horde_line("Chosen") == line - 1 && horde_lines[line].x < 0.5f &&
              horde_lines[line].y > horde_lines[line - 1].y,
          "waiting under left offer");
    horde_row(2, 4, "break", 9, "0,0,0,0,0,0,2,0,0,0,0,0,K,K");
    horde_draw();
    line = horde_line("Waiting for Theo");
    CHECK(line > 0 && horde_line("Chosen") == line - 1 && horde_lines[line].x > 0.5f,
          "waiting under right offer");
    horde_row(1, 4, "break", 9, "0,0,0,0,0,0,1,0,0,0,0,0,,K");
    horde_draw();
    CHECK(horde_line("Waiting for Theo") < 0, "all chosen");
    horde_snapshot(4, "break", 9, "2", 0, 275, 600);
    horde_draw();
    CHECK(horde_line("Waiting for Theo") < 0, "alone");
    horde_row(1, 4, "won", 10, up);
    horde_row(2, 4, "won", 10, full);
    horde_snapshot(4, "won", 10, "12", 0, 280, 0);
    horde_tick();
    horde_draw();
    CHECK(horde_line("All ten waves clear") == 0 && horde_line("Feeding time") < 0,
          "win omits the wave name");
    horde_row(1, 5, "over", 10, up);
    horde_row(2, 5, "over", 10, full);
    horde_snapshot(5, "over", 10, "12", 0, 280, 0);
    horde_tick();
    horde_draw();
    CHECK(horde_line("Feeding time") == 1 && running(0) && !log_has(0, "error"), "loss names the wave");
    finish();
}

static void horde_guest(void)
{
    horde_start(0, NULL);
    horde_row(2, 4, "wave", 6, "0,0,0,0,0,0,0,0,0,6,0,0,,C");
    horde_tick();
    horde_draw();
    CHECK(!horde.shotguns && !horde_line_count && !G.down_calls, "row alone has no effects");
    horde_snapshot(4, "wave", 6, "12", 8, 170, 4480);
    horde_tick();
    horde_draw();
    CHECK(!horde.shotguns && !horde_line_count, "wait for all rows");
    horde_row(1, 4, "wave", 6, horde_empty);
    horde_tick();
    CHECK(horde.shotguns == 1 && horde.shells == 3 && !horde.count, "join during wave six");
    horde_tick();
    horde_tick();
    CHECK(horde.shells == 4, "late joiner gets only the next timed box");
    horde_snapshot(4, "wave", 6, "12", 8, 171, 4490);
    horde_tick();
    CHECK(horde.shells == 4, "clock correction cannot repeat a box");
    nx_luau_event ev = {.kind = NX_EV_DAMAGE, .str = "blast", .ent = {1, G.ents[1].gen}};
    double amount = 150;
    CHECK(!nx_luau_dispatch(G.h, &ev, &amount) && amount == 99, "guest guards his own lethal hit");
    G.ents[1].hp = 1;
    horde_tick();
    CHECK(G.down[0] && G.sends == 1 && G.nsent == 5 && G.sent[0].type == NX_NET_VEC3 &&
              G.sent[0].as.v[1] == 80 && G.sent[2].as.u == 2, "guest reports his place and seat");
    horde_snapshot(4, "wave", 6, "12", 8, 191, 6500);
    G.ents[1].pos[0] = 81;
    G.ents[1].pos[1] = 71;
    horde_tick();
    CHECK(G.ents[1].pos[0] == 0 && G.ents[1].pos[1] == 71, "held at the spot at current height");
    horde_row(2, 4, "wave", 6, "0,0,1,1,0,0,0,0,0,6,0,0,,C");
    horde_tick();
    horde_tick();
    CHECK(!G.down[0] && horde.hits == 3 && nx_luau_dispatch(G.h, &ev, &amount),
          "host rescue pays once and protects");
    CHECK(horde.shells == 4, "no timed shells while down or paid later on rescue");
    G.ents[1].hp = 0;
    G.ents[1].alive = 0;
    horde_tick();
    G.ents[1].hp = 100;
    G.ents[1].alive = 1;
    horde_tick();
    CHECK(horde.shotguns == 2 && horde.shells == 7 && G.down[0], "guest respawn gets a gun and stays down");
    horde_row(1, 4, "over", 6, "2,340,0,0,0,0,0,0,0,0,0,0,,C");
    horde_row(2, 4, "over", 6, "1,500,1,1,0,0,0,0,0,6,0,0,,C");
    horde_snapshot(4, "over", 6, "12", 0, 200, 0);
    CHECK(nx_luau_dispatch(G.h, &ev, &amount), "guest protected as soon as the result arrives");
    horde_tick();
    CHECK(horde.runner_up, "results show the highest score first and use singular counts");
    horde_snapshot(5, "count", 0, "12", 0, 0, 0);
    horde_tick();
    horde_row(1, 5, "count", 0, horde_empty);
    horde_row(2, 5, "count", 0, horde_empty);
    G.ents[1].hp = 3;
    horde_tick();
    horde_tick();
    CHECK(G.ents[1].hp >= 200 && nx_luau_dispatch(G.h, &ev, &amount),
          "guest starts fresh and stays protected");
    CHECK(running(0) && !log_has(0, "error"), "guest script healthy");
    finish();
}

static void horde_scans(void)
{
    horde_start(2, NULL);
    for (int i = 0; i < 24; i++)
        horde_tick();
    CHECK(horde.scans == 1, "keep valid player handles");
    G.ents[2].gen++;
    horde.urgent = 1;
    horde_tick();
    horde.team = 3;
    uint32_t id = new_ent("player");
    G.ents[id].pos[1] = 80;
    G.ents[id].hp = 100;
    nx_luau_event join = {.kind = NX_EV_NET_JOIN, .num = id, .str = "Sam"};
    nx_luau_dispatch(G.h, &join, NULL);
    horde.urgent = 1;
    horde_tick();
    for (int i = 0; i < 9; i++)
        horde_tick();
    CHECK(horde.scans == 3, "no repeated scan after join");
    G.ents[2].gen = 0;
    horde.urgent = 1;
    for (int i = 0; i < 24; i++)
        horde_tick();
    CHECK(horde.scans == 6, "retry missing body once per second");
    finish();
}

static void horde_host(void)
{
    horde_start(1, NULL);
    horde_use(1);
    for (int i = 0; i < 180 && !horde.count; i++)
        horde_tick();
    horde_use(0);
    G.alone = 0;
    horde.team = 2;
    G.ents[2] = G.ents[1];
    nx_luau_event start = {.kind = NX_EV_NET_SESSION_START, .flag = 1};
    nx_luau_event join = {.kind = NX_EV_NET_JOIN, .num = 2, .str = "Sam"};
    nx_luau_dispatch(G.h, &start, NULL);
    nx_luau_dispatch(G.h, &join, NULL);
    horde.urgent = 1;
    horde_tick();
    CHECK(horde.wave == 1 && horde.left == 7, "hosting keeps the current solo wave");
    G.ents[2].pos[0] = 500;
    G.ents[1].hp = 3;
    nx_luau_event hit = {.kind = NX_EV_DAMAGE, .str = "shot", .ent = {1, G.ents[1].gen}};
    double amount = 22;
    nx_luau_dispatch(G.h, &hit, &amount);
    for (int i = 0; i < 34; i++)
        horde_tick();
    CHECK(log_has(0, "second wind") && !G.down[0], "host keeps second wind when a friend joins");
    finish();
}

static void horde_low_ceiling(void)
{
    horde_start(2, NULL);
    horde.ceiling = 270;
    horde_use(1);
    for (int i = 0; i < 2000 && horde.wave < 5; i++) {
        horde_tick();
        for (int j = 3; j < MAXENTS; j++)
            G.ents[j].gen = 0;
    }
    horde_use(0);
    int before = horde.count, left = horde.left;
    for (int i = 0; i < 69; i++)
        horde_tick();
    CHECK(horde.wave == 5 && horde.left == left && horde.count == before, "wait seven seconds for the tank");
    horde_tick();
    CHECK(horde.left == left+1 && horde.count == before+1, "first jumper takes the tank's place");
    horde_tick();
    int jumpers = 0;
    for (int i = 3; i < MAXENTS; i++)
        jumpers += G.ents[i].gen && !strcmp(G.ents[i].kind, "beast_jumpbrute");
    CHECK(jumpers == 2 && horde.left == left+1 && !log_has(0, "dropped"), "two jumpers fit the low ceiling");
    finish();
}

static const char *horde_full = "This map is full. Pick up what is lying about.";

static void horde_capacity(void)
{
    horde_start(2, NULL);
    horde.pool_full = 1;
    horde_use(1);
    for (int i = 0; i < 220 && !horde.attempts; i++)
        horde_tick();
    horde_use(0);
    for (int i = 0; i < 49; i++)
        horde_tick();
    horde_draw();
    CHECK(horde.attempts && horde_line(horde_full) < 0, "brief spawn failures give no warning");
    for (int i = 0; i < 3; i++)
        horde_tick();
    horde_draw();
    CHECK(!horde.count && horde.left == 10 && horde_line(horde_full) >= 0 &&
          strlen(horde.vars[0]) >= 4 && !strcmp(horde.vars[0]+strlen(horde.vars[0])-4, ",2,0"),
          "five seconds of spawn failures warn the team without losing the queue");
    horde.pool_full = 0;
    for (int i = 0; i < 10 && !horde.count; i++)
        horde_tick();
    horde_draw();
    CHECK(horde.count && horde_line(horde_full) < 0, "a free slot clears the warning");
    finish();
}

static void horde_blocked(void)
{
    horde_start(2, NULL);
    horde_use(1);
    for (int i = 0; i < 180 && !horde.wave; i++)
        horde_tick();
    horde_use(0);
    CHECK(horde.wave == 1 && horde.left == 10 && log_count(0, "Run start") == 1 &&
          log_has(0, "places, 2 players, warrior, custom/map_m1__start"), "run start log");
    horde.blocked = 1;
    for (int i = 1; i <= 451; i++) {
        horde_tick();
        if (i == 249 || i == 251 || i == 449 || i == 451)
            CHECK(horde.shells == 1 + (i >= 250) + (i >= 450), "regular shells then boxes at 25 and 45 seconds");
    }
    horde_draw();
    CHECK(horde.left==10 && !horde.clear && !horde.count && !horde.score && !log_has(0,"dropped") &&
          horde_line("They cannot reach you here. Walk on.")>=0, "no free clears while stranded");
    horde.blocked=0;
    for (int i=0;i<250 && !horde.count;i++)
        horde_tick();
    horde_draw();
    CHECK(horde.count && horde_line("They cannot reach you here. Walk on.")<0, "the wave resumes after walking on");
    finish();
}

static void horde_retry(void)
{
    horde_start(1, NULL);
    horde_use(1);
    for (int i = 0; i < 180 && !horde.count; i++)
        horde_tick();
    horde_use(0);
    nx_luau_event shot = {.kind = NX_EV_DAMAGE, .str = "shot", .ent = {1, G.ents[1].gen}};
    double amount = 22;
    G.ents[1].hp = 3;
    CHECK(nx_luau_dispatch(G.h, &shot, &amount), "would fall at three health");
    horde_tick();
    CHECK(G.down[0] && !horde.result, "solo gets a second wind");
    for (int i = 0; i < 55; i++)
        horde_tick();
    CHECK(!G.down[0] && G.ents[1].hp >= 60 && log_has(0, "second wind"), "solo got up");
    G.ents[1].hp = 3;
    CHECK(nx_luau_dispatch(G.h, &shot, &amount), "second lethal shot");
    horde_tick();
    CHECK(!horde.result, "queued deaths get a turn");
    horde_tick();
    CHECK(horde.result && nx_luau_dispatch(G.h, &shot, &amount), "shots in flight cannot kill after a loss");
    uint32_t brute = 2;
    while (brute < MAXENTS && !horde_kind(NULL, G.ents[brute].kind))
        brute++;
    CHECK(brute < MAXENTS && !G.ents[brute].alive && horde.cleanups, "a brute was killed after the loss");
    for (int i = 0; i < 39; i++)
        horde_tick();
    CHECK(nx_luau_dispatch(G.h, &shot, &amount), "protected for four seconds");
    horde_tick();
    CHECK(!nx_luau_dispatch(G.h, &shot, &amount), "map damage resumes");
    horde_use(1);
    for (int i = 0; i < 60 && horde.shotguns < 2; i++)
        horde_tick();
    CHECK(horde.shotguns == 2 && G.ents[1].hp >= 200 && horde.max_payments <= 10,
          "fresh health after a wipe, spread across ticks");
    if (brute < MAXENTS) {
        int cleanups = horde.cleanups;
        G.ents[brute].alive = 1;
        horde_tick();
        CHECK(horde.cleanups == cleanups + 1, "a brute from the lost run cannot get back up on the retry");
    }
    finish();
}

static void horde_rescue(void)
{
    horde_start(2, NULL);
    horde_use(1);
    for (int i = 0; i < 150 && !horde.count; i++)
        horde_tick();
    horde_use(0);
    nx_luau_event ev = {.kind = NX_EV_DAMAGE, .str = "shot", .ent = {1, G.ents[1].gen}};
    double amount = 220;
    CHECK(!nx_luau_dispatch(G.h, &ev, &amount) && amount == 199, "host stops on one health");
    G.ents[1].hp = 1;
    horde_tick();
    CHECK(G.down[0] && nx_luau_dispatch(G.h, &ev, &amount), "the downed host takes no damage");
    for (int i = 0; i < 18; i++)
        horde_tick();
    G.ents[2].pos[0] = 121;
    horde_tick();
    G.ents[2].pos[0] = 120;
    for (int i = 0; i < 25; i++)
        horde_tick();
    CHECK(G.down[0], "leaving the rescue range breaks progress");
    for (int i = 0; i < 6; i++)
        horde_tick();
    CHECK(!G.down[0] && horde.hits == 8 && log_has(0, "Rescue"), "a friend revives the host");
    CHECK(!log_has(0, "error") && running(0), "host script healthy");
    finish();
}

static void horde_interrupted(int cut)
{
    horde_start(3, NULL);
    horde.cut = cut;
    horde_use(1);
    for (int i = 0; i < 300 && !horde.count; i++)
        horde_tick();
    horde_use(0);
    CHECK(horde.count && G.ents[1].hp == 200 && horde.hits == 5, "search and health recover after interruption");
    for (int i = 0; i < 900 && horde.wave < 2 && running(0); i++) {
        for (int j = 4; j < MAXENTS; j++) {
            fent *e = &G.ents[j];
            if (e->gen && horde_kind(NULL, e->kind) && horde.wakes == horde.count)
                e->gen = 0;
        }
        horde_tick();
    }
    CHECK(!horde.cut && log_count(0, "CPU budget exceeded") == 1 && !log_has(0, "error in") && running(0),
          "one real tick abort without recurring errors");
    CHECK(horde.wave == 2 && horde.count == 12 && horde.wakes == 12 && horde.score == 0,
          "lost death events retire every arrival without scoring");
    for (int i = 0; i < 3; i++)
        horde_tick();
    CHECK(horde.gifts == 2 && log_count(0, "Wave 2 start") == 1, "the remaining events were delivered once");
    finish();
}

static void horde_missed_hits(void)
{
    horde_start(1, NULL);
    horde_use(1);
    for (int i = 0; i < 350 && horde.count < 4; i++)
        horde_tick();
    horde_use(0);
    G.ents[1].hp = -19;
    G.ents[1].alive = 0;
    horde.cut = CUT_CLEANUP;
    for (int i = 0; i < 4; i++)
        horde_tick();
    CHECK(horde.count >= 4 && horde.cleanups == horde.count && horde.result && !horde.best && running(0)
          && log_count(0, "CPU budget exceeded") == 1, "real death and interrupted result clean up once");
    nx_luau_event end = {.kind = NX_EV_MAP_END, .str = "arena", .str2 = "death"};
    nx_luau_dispatch(G.h, &end, NULL);
    G.ents[1].hp = 100;
    G.ents[1].alive = 1;
    ev_simple(NX_EV_MAP_START);
    horde.result = 0;
    horde_tick();
    CHECK(horde.result && !G.down[0], "restart shows the recorded loss");
    finish();
}

static void horde_surrounded(void)
{
    horde_start(8, NULL);
    for (int i = 2; i <= 8; i++)
        G.ents[i].pos[0] = (float)(45 * (i - 1));
    horde_use(1);
    for (int i = 0; i < 300 && !horde.wave; i++)
        horde_tick();
    horde_use(0);
    for (int i = 0; i < 99; i++)
        horde_tick();
    CHECK(horde.wave == 1 && !horde.count && horde.left == 18, "eight views cover the open floor");
    horde_tick();
    CHECK(horde.count && horde.left == 18 && !horde.score, "a distant monster comes at ten seconds");
    finish();
}

static void horde_down(int peer, int seat, float x)
{
    nx_net_value msg[] = {{.type = NX_NET_VEC3, .as.v = {x, 80, 0}},
                          {.type = NX_NET_U32, .as.u = (uint32_t)horde.id},
                          {.type = NX_NET_U32, .as.u = (uint32_t)seat},
                          {.type = NX_NET_U16, .as.u = 0},
                          {.type = NX_NET_U8, .as.u = 1}};
    CHECK(!!nx_luau_net_deliver(G.h, 0, 1, peer, msg, 5) == !!isfinite(x), "down accepts only finite places");
}

static void horde_traffic(void)
{
    horde_start(25, NULL);
    for (int i = 1; i <= 5; i++) {
        horde_tick();
        CHECK(horde.rows == 5*i, "send all 25 rows in five batches");
    }
    for (int i = 1; i <= 25; i++)
        CHECK(*horde.vars[i], "every guest gets a row");
    finish();
    horde_start(8, NULL);
    horde.reject = 2;
    horde_tick();
    CHECK(horde.id && !*horde.vars[2], "a failed row cannot hold up the snapshot");
    horde.reject = 0;
    horde_tick();
    CHECK(*horde.vars[2], "failed row retried without another change");
    horde_use(1);
    for (int i = 0; i < 300 && !horde.wave; i++)
        horde_tick();
    horde_use(0);
    for (int i = 2; i <= 8; i++)
        horde_down(i, i, 0);
    horde_tick();
    int rows = horde.rows;
    for (int i = 0; i < 20; i++) {
        G.ents[1].pos[0] = i%2 ? 119 : 121;
        horde_tick();
    }
    CHECK(horde.rows > rows && horde.rows-rows <= 7*8, "at most four rescue rows per player per second");
    G.ents[1].pos[0] = 121;
    for (int i = 0; i < 3; i++)
        horde_tick();
    CHECK(strstr(horde.vars[2], "wave1,2,0,0,1,0,0,0,"), "last helper change survives throttling");
    finish();
}

static void horde_last_kill(void)
{
    horde_start(2, NULL);
    horde_use(1);
    int kills = 0;
    for (int i = 0; i < 500 && kills < 10; i++) {
        horde_tick();
        for (uint32_t j = 3; j < MAXENTS; j++) {
            fent *e = &G.ents[j];
            if (!e->gen || !e->alive || !horde_kind(NULL, e->kind))
                continue;
            e->alive = 0;
            nx_luau_event death = {.kind = NX_EV_DEATH, .ent = {j, e->gen}, .ent2 = {1, G.ents[1].gen}};
            if (++kills == 10) {
                horde_down(2, 2, 0);
                G.ents[1].hp = 3;
                nx_luau_event hit = {.kind = NX_EV_DAMAGE, .str = "shot", .ent = {1, G.ents[1].gen}};
                double amount = 10;
                nx_luau_dispatch(G.h, &hit, &amount);
                horde_tick();
                CHECK(G.down[0] && horde.left == 1, "wipe waits for the last death");
            }
            nx_luau_dispatch(G.h, &death, NULL);
        }
    }
    double score = horde.score;
    horde_tick();
    CHECK(kills == 10 && horde.clear && !G.down[0] && horde.score > score,
          "last kill scores before the wipe");
    finish();
}

static void horde_cached_guest(void)
{
    horde_start(2, NULL);
    horde_use(1);
    for (int i = 0; i < 250 && !horde.count; i++)
        horde_tick();
    horde_use(0);
    G.ents[2].alive = 0;
    horde_down(2, 2, 800);
    int scans = horde.scans;
    for (int i = 0; i < 15; i++)
        horde_tick();
    CHECK(horde.scans == scans, "a downed guest still owns his body");
    horde.team = 3;
    G.ents[3].gen = 0;
    uint32_t id = new_ent("player");
    nx_luau_event join = {.kind = NX_EV_NET_JOIN, .num = 3, .str = "Mara"};
    nx_luau_dispatch(G.h, &join, NULL);
    G.ents[id].pos[0] = 500;
    horde.urgent = 1;
    for (int i = 0; i < 17; i++)
        horde_tick();
    CHECK(log_has(0, "Rescue\t2") && horde.scans == scans + 1,
          "rescued through a scan that omits the downed guest");
    int live = horde.count;
    G.alone = 1;
    ev_simple(NX_EV_NET_SESSION_END);
    CHECK(live && horde.cleanups == live && !horde.score, "host retires the wave on disconnect");
    finish();
}

static void horde_respawn_rescue(void)
{
    horde_start(2, NULL);
    horde_use(1);
    for (int i = 0; i < 200 && !horde.wave; i++)
        horde_tick();
    horde_use(0);
    horde_down(2, 1, 0);
    horde_tick();
    horde_draw();
    CHECK(horde_line("Sam is down") < 0, "a former seat cannot report a fall");
    horde_down(2, 2, 800);
    G.ents[2].gen++;
    G.ents[2].alive = 0;
    horde.urgent = 1;
    for (int i = 0; i < 32; i++)
        horde_tick();
    CHECK(!log_has(0, "Rescue"), "old place too far to rescue");
    horde_down(2, 2, 30);
    horde_down(2, 2, NAN);
    horde_down(2, 2, INFINITY);
    for (int i = 0; i < 32; i++)
        horde_tick();
    CHECK(log_count(0, "Down\t2") == 1 && log_has(0, "Rescue\t2"),
          "rescued at the last finite place after the body went stale");
    finish();
}

static void horde_return(void)
{
    horde_start(0, NULL);
    const char *paid = "0,0,1,1,0,0,0,0,6,6,1,1,N,C";
    horde_row(2, 8, "wave", 6, paid);
    horde_snapshot(8, "wave", 6, "2", 6, 110, 300);
    horde_tick();
    horde_tick();
    CHECK(horde.subguns == 1 && horde.hits == 4 && horde.shotguns == 1,
          "guest has already received his rewards");
    nx_luau_event end = {.kind = NX_EV_MAP_END, .str = "arena", .str2 = "death"};
    nx_luau_dispatch(G.h, &end, NULL);
    int reads = horde.read;
    ev_simple(NX_EV_MAP_START);
    horde_tick();
    horde_draw();
    CHECK(horde.read == reads + 26 && horde_line("6/10 Look up") == 0 && G.down[0] && !horde.best &&
              horde.shotguns == 2 && horde.shells == 6 && horde.hits == 4 && horde.subguns == 1,
          "guest death keeps the run and paid serials, and reissues the gun and shells");
    horde_row(2, 8, "break", 6, paid);
    horde_snapshot(8, "break", 6, "2", 0, 115, 100);
    G.ents[1].hp = 110;
    horde_tick();
    CHECK(!G.down[0] && G.ents[1].hp == 190, "second helping adds forty after healing");
    nx_luau_dispatch(G.h, &end, NULL);
    ev_simple(NX_EV_MAP_START);
    horde_tick();
    horde_draw();
    CHECK(horde.shotguns == 3 && horde.shells == 9 && horde.hits == 8 && horde.subguns == 1 &&
              horde_line("Wave 6 clear") >= 0 && !horde.best,
          "death in a break keeps the choices and grants");
    horde_row(2, 8, "wave", 7, "0,0,2,1,0,0,0,0,6,6,1,1,N,C");
    horde_snapshot(8, "wave", 7, "2", 5, 120, 400);
    horde_tick();
    CHECK(G.down[0], "guest is marked down before a new run");
    int reports = G.sends;
    nx_luau_dispatch(G.h, &end, NULL);
    G.ents[1].pos[0] = 750;
    ev_simple(NX_EV_MAP_START);
    horde_tick();
    CHECK(G.down[0] && G.sends == reports+1 && G.sent[0].type == NX_NET_VEC3 &&
          G.sent[0].as.v[0] == 750 && G.sent[3].as.u == 1, "return while down reports the new place");
    horde_row(2, 9, "count", 0, horde_empty);
    horde_draw();
    CHECK(horde_line("7/10 Incoming") == 0 && G.down[0],
          "a future row waits without changing the current run");
    horde_snapshot(9, "count", 0, "2", 0, 0, 0);
    horde_tick();
    horde_draw();
    CHECK(!G.down[0] && horde_line("Best   7 cleared   10164 points   01:00") >= 0,
          "skipped result clears the mark");
    horde_row(2, 9, "wave", 1, "0,0,1,0,0,0,0,0,0,0,0,0,,C");
    horde_snapshot(9, "wave", 1, "2", 10, 0, 0);
    horde_tick();
    CHECK(G.down[0], "new run accepts a down");
    horde_row(2, 9, "over", 1, horde_empty);
    horde_row(1, 9, "over", 1, horde_empty);
    horde_snapshot(9, "over", 1, "12", 0, 3, 0);
    horde_tick();
    CHECK(!G.down[0] && horde.best, "new run ends cleanly");
    finish();
}

static void horde_recovery(void)
{
    horde_start(0, NULL);
    horde_snapshot(12, "wave", 6, "12", 6, 110, 400);
    horde_row(2, 12, "wave", 6, "0,0,1,0,0,0,0,0,6,0,1,1,N,C");
    snprintf(horde.vars[1], sizeof horde.vars[1], "12,wave6,1,%s,", horde_empty);
    int reads = horde.read;
    for (int i = 0; i < 19; i++)
        horde_tick();
    CHECK(!horde.shotguns && horde.read == reads, "wait for the missed callback");
    horde_tick();
    CHECK(horde.read == reads + 26 && G.down[0] && horde.shotguns == 1 && horde.shells == 1 &&
          horde.subguns == 1 && horde.hits == 1, "all kept values read again after two seconds");
    strcpy(horde.vars[2], "12,wave6,3,0,0,0,0,0,0,0,0,6,6,1,1,,C,");
    for (int i = 0; i < 20; i++)
        horde_tick();
    CHECK(horde.read == reads + 52 && !G.down[0] && !G.sends && horde.shotguns == 2 &&
          horde.shells == 4 && horde.subguns == 2 && horde.hits == 2,
          "polling continues, new seat clears fall and starts fresh payments");
    horde_draw();
    CHECK(horde_line("6 left   01:52") >= 0, "an unchanged snapshot does not rewind the guest clock");
    horde_row(2, 13, "count", 0, horde_empty);
    horde_snapshot(13, "count", 0, "2", 0, 0, 0);
    nx_luau_event end = {.kind = NX_EV_MAP_END, .str = "arena", .str2 = "load"};
    nx_luau_dispatch(G.h, &end, NULL);
    ev_simple(NX_EV_MAP_START);
    horde_snapshot(13, "wave", 1, "2", 10, 0, 0);
    horde_row(2, 13, "wave", 1, horde_empty);
    for (int i = 0; i < 49; i++)
        horde_tick();
    CHECK(horde.shotguns == 2, "early map state still guarded");
    horde_tick();
    CHECK(horde.shotguns == 3, "early countdown cannot lock the guest out beyond five seconds");
    finish();
}

static void horde_maps(void)
{
    horde_start(0, NULL);
    horde_row(2, 11, "wave", 1, horde_empty);
    horde_snapshot(11, "wave", 1, "2", 7, 4, 400);
    horde_tick();
    nx_luau_event end = {.kind = NX_EV_MAP_END, .str = "arena", .str2 = "exit"};
    nx_luau_dispatch(G.h, &end, NULL);
    ev_simple(NX_EV_MAP_START);
    horde_tick();
    horde_draw();
    CHECK(!horde_line_count && horde.shotguns == 1, "previous map is ignored");
    horde_snapshot(12, "wave", 1, "2", 7, 4, 400);
    horde_tick();
    CHECK(horde.shotguns == 1, "previous row cannot equip a new run");
    horde_row(2, 12, "wave", 1, horde_empty);
    horde_tick();
    horde_draw();
    CHECK(horde.shotguns == 2 && horde_line("1/10 Knock twice") == 0, "unchanged row on next map");
    int reads = horde.read;
    ev_simple(NX_EV_NET_SESSION_START);
    CHECK(horde.read == reads + 26, "session start reads all synced values");
    horde_packet(0, "12,wave,2,1,2,0,1,0,0,0,0,7,0,0,0,1900,1900,0,1,0");
    horde_draw();
    CHECK(horde_line("They cannot reach you here. Walk on.") >= 0, "guest also sees the blocked prompt");
    horde_packet(0, "12,wave,2,1,2,0,1,0,0,0,0,7,0,0,0,1900,1900,0,2,0");
    horde_draw();
    CHECK(horde_line(horde_full) >= 0 && horde_line("They cannot reach you here. Walk on.") < 0,
          "a full map replaces the guest's walking prompt");
    finish();
    horde_start(2, NULL);
    horde_tick();
    int first = horde.id;
    ev_simple(NX_EV_MAP_START);
    horde.urgent = 1;
    horde_tick();
    CHECK(first > 0 && horde.id > first, "host changes the run number on every map");
    finish();
}

static void horde_records(void)
{
    unsigned char *before = NULL, *after = NULL;
    size_t n = 0, m = 0;
    horde_start(0, NULL);
    horde_packet(1, "7,won10,1,1,200,0,0,0,0,0,0,0,0,0,0,,K,Theo");
    horde_packet(0, "7,won,1,10,1,10,0,0,0,0,0,0,200,0,0,30000,0,0,0,0");
    horde_tick();
    CHECK(!horde.best && nx_luau_store_export(G.h, 0, &before, &n) && n == 8, "spectator earns no record");
    horde_row(2, 8, "wave", 6, horde_empty);
    horde_snapshot(8, "wave", 6, "2", 7, 200, 300);
    horde_tick();
    horde_packet(1, "8,over6,1,1,200,0,0,0,0,0,0,0,0,0,0,,K,Theo");
    horde_packet(2, "8,over6,2,0,0,1,0,0,0,0,0,0,0,0,0,,K,Everybody left the game");
    horde_snapshot(8, "over", 6, "12", 2, 250, 0);
    horde_tick();
    nx_luau_event join = {.kind = NX_EV_NET_JOIN, .num = 1, .str = "Max"};
    nx_luau_dispatch(G.h, &join, NULL);
    horde_packet(1, "8,over6,1,9,999,0,0,0,0,0,0,0,0,0,0,,K,Max");
    horde_draw();
    CHECK(horde_line("Theo    1 kill    200 points    0 downs") >= 0, "frozen result retains names and rows");
    CHECK(horde_line("\"Everybody left the game\"    0 kills    0 points    1 down") >= 0, "quote sentence names in results");
    CHECK(nx_luau_store_export(G.h, 0, &after, &m) && m > 16 && !memcmp(after + 9, "horde_2", 7),
          "participant saves under the right team size");
    CHECK(nx_luau_store_import(G.h, 0, before, n), "load earlier records");
    free(before);
    ev_simple(NX_EV_LOAD);
    CHECK(nx_luau_store_export(G.h, 0, &before, &n) && n == m && !memcmp(before, after, n),
          "load preserves newer record");
    free(after);
    free(before);
    finish();
}

static void horde_revived(void)
{
    horde_start(2, NULL);
    horde_use(1);
    for (int i = 0; i < 250 && !horde.count; i++)
        horde_tick();
    horde_use(0);
    for (uint32_t j = 3; j < MAXENTS; j++) {
        fent *e = &G.ents[j];
        if (!e->gen || !horde_kind(NULL, e->kind))
            continue;
        nx_luau_event death = {.kind = NX_EV_DEATH, .ent = {j, e->gen}, .ent2 = {1, G.ents[1].gen}};
        e->alive = 0;
        nx_luau_dispatch(G.h, &death, NULL);
        horde_tick();
        double first = horde.score;
        e->alive = 1;
        horde_tick();
        nx_luau_dispatch(G.h, &death, NULL);
        horde_tick();
        CHECK(first > 0 && first == horde.score && horde.cleanups, "a risen corpse is killed without points");
        break;
    }
    CHECK(horde.cleanups, "revived monster retired");
    finish();
}

static void horde_crowd(void)
{
    static const char *cases[] = {
        "local views={} for i=1,25 do views[i]={pos=v(0,80,0),eye=v(0,141,0)} end\n"
        "local at=v(-800,80,0) local dest=v(800,0,0) local seen={}\n"
        "ray=function(a,b,id) rays+=1 if id and a.x==0 and b.x~=0 then\n"
        " if b.x==800 then seen[id]=true end return a end\n"
        " if a.y>0 and b.y<=0 then return v(b.x,0,b.z) end end\n"
        "floor=ground.new(ray) floor.spots={{pos=dest,via=dest,room=320,walk=800}}\n"
        "r.left,r.moved=5,0 living[1]={kind='T',near=800,since=0,ent={alive=true,pos=at,set_pos=function(_,p) at=p return true end}}\n"
        "for i=1,30 do rays=0 r.age=7+i/60 ground.begin(floor,1/60,views) track() assert(rays<=61) if r.moved>0 then break end end\n"
        "assert(at==v(800,80,0)) for i=1,25 do assert(seen[i]) end\n"
        "floor.recent={} rays=0 ground.begin(floor,1/60,views)\n"
        "assert(not ground.pick(floor,320,0,v(-800,80,0)) and floor.probe)\n"
        "rays=0 ground.begin(floor,1/60,views) assert(not ground.pick(floor,320,0,v(600,80,0)) and not floor.probe)\n"
        "print('relocated')",
        "for i=1,25 do run.join(r,i) bodies[i]={alive=true,pos=v(i,80,0),ori=v(0,0,0)} end\n"
        "run.start(r) run.step(r,3,{}) run.down(r,1,0,1,0,v(1,80,0)) run.down(r,2,0,1,0,v(2,80,0))\n"
        "ray=function(a,b) rays+=1 if a.x==1 or b.x~=25 then return a end end\n"
        "for i=1,90 do rays=0 local _,h=players(0,nil) assert(rays<=20) run.step(r,0.1,h) end\n"
        "assert(r.people[1].down and r.people[2].ups==1) print('rescued')",
        "screen.names={} for i=1,25 do run.join(r,i) end state.record(r,screen,{},false)\n"
        "screen.resultTime=11 state.record(r,screen,{},false) assert(screen.resultTime==0) print('first page')",
        "local views={} for i=1,25 do views[i]={pos=v(0,80,0),eye=v(0,141,0),dir=v(-1,0,0)} end\n"
        "local nearest=ground.nearest local checks=0\n"
        "ground.nearest=function(...) checks+=1 return nearest(...) end\n"
        "floor=ground.new(function(a,b) if a.y>0 and b.y<=0 then return v(b.x,0,b.z) end end)\n"
        "local goal=v(1200,0,0) floor.spots={{pos=goal,via=goal,walk=1200}}\n"
        "for i=1,80 do floor.spots[i+1]={pos=v(i,0,0),walk=800} end\n"
        "r.left=14 for i=1,14 do living[i]={near=math.huge,ent={alive=true,pos=goal}} end\n"
        "local found for i=1,14 do checks=0 r.age=5+i/60 ground.begin(floor,1/60,views) track() assert(checks==1)\n"
        " if not found then found=ground.pick(floor,nil,r.age) assert(checks<=9) end end\n"
        "assert(found==v(1200,80,0)) for _,m in living do assert(m.check) end print('bounded search')"
    };
    const char *marks[] = {"relocated", "rescued", "first page", "bounded search"};
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; ++i) {
        char script[35000];
        snprintf(script, sizeof script, "%s\n%s", horde_code[0], cases[i]);
        horde_start(25, script);
        CHECK(log_has(0, marks[i]), marks[i]);
        finish();
    }
}

static void test_horde(void)
{
    int loaded = horde_files();
    CHECK(loaded, "read the Horde Co-op scripts");
    if (!loaded)
        return;
    horde_crowd();
    char older[33000];
    snprintf(older, sizeof older, "local player={}\n%s", horde_code[0]);
    horde_start(1, older);
    horde_draw();
    CHECK(G.ndefined == 0 && horde_line_count == 1 &&
              horde_line("Horde Co-op needs Nextural 1.1.0-beta.5 or newer") == 0,
          "old loader gets only a warning");
    finish();
    horde_start(1, horde_rules);
    CHECK(log_has(0, "rules passed"), "Horde damage, choices, rescue and score");
    finish();
    horde_start(1, horde_waves);
    CHECK(log_has(0, "waves passed"), "group draws, delay, live gates and reinforcements");
    finish();
    horde_start(1, horde_gifts);
    CHECK(log_has(0, "gifts passed"), "solo wind, joining and skipping held gifts");
    finish();
    horde_start(1, horde_decks);
    CHECK(log_has(0, "decks passed"), "all 362880 solo decks have nine distinct choices");
    finish();
    horde_start(1, horde_ground);
    CHECK(log_has(0, "ground passed"), "Horde hall, door, stairs and pit");
    finish();
    horde_start(1, NULL);
    horde_use(1);
    for (int i = 0; i < 400 && horde.count < 6; i++)
        horde_tick();
    CHECK(!horde.moves && horde.count == 6, "no move without cover");
    ev_simple(NX_EV_NET_SESSION_END);
    CHECK(!horde.cleanups && horde.count == 6, "a refused join leaves the solo wave alone");
    horde.cover = 1;
    for (int i = 0; i < 90 && !horde.moves; i++)
        horde_tick();
    CHECK(horde.moves && running(0) && !log_has(0, "error"), "rescue a stranded monster");
    finish();
    for (int cut = CUT_SEARCH; cut <= CUT_SEND; cut++)
        horde_interrupted(cut);
    horde_missed_hits();
    horde_play(1, 99);
    horde_play(2, 158);
    horde_play(8, 238);
    horde_play(25, 288);
    horde_scans();
    horde_recovery();
    horde_maps();
    horde_return();
    horde_respawn_rescue();
    horde_cached_guest();
    horde_traffic();
    horde_last_kill();
    horde_surrounded();
    horde_records();
    horde_revived();
    horde_host();
    horde_low_ceiling();
    horde_capacity();
    horde_blocked();
    horde_retry();
    horde_hud();
    horde_guest();
    horde_rescue();
}
