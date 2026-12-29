#include "nx_gamedata.h"
#include "nx_campaign.h"
#include <assert.h>
#include <string.h>
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#include <time.h>
#define GD(s) { (const unsigned char *)(s), sizeof(s)-1 }
static int item(void *p, const char *s) { (void)p; return strcmp(s,"item_test")==0; }
static void warn(void *p, const char *m, size_t f, size_t l, const char *s)
{ (void)m; (void)f; (void)l; (void)s; ++*(int *)p; }
static void gd_tests(void)
{
    nx_gd_row rows[] = {
        {"player","speed",NX_GD_F32,0,100,{.number=10},1},
        {"player","count",NX_GD_I32,0,20,{.number=3},2},
        {"player","flag",NX_GD_BOOL,0,1,{.number=0},3},
        {"player","drops",NX_GD_DROPS,0,8,{.number=0},4}
    };
    nx_gd_file f[] = { GD("\xef\xbb\xbf[player]\r\nspeed *= 2 # ok\r\ncount *= 1.5\nflag = 1\ndrops = item_test:0.5\n"),
                       GD("[player]\nspeed *= 3\ncount = 44\nflag *= 0\ndrops = item_bad:0.2\nspeed=nan\nunknown=1\n") };
    nx_gd_mod mods[] = {{"aa",0,f,1},{"bb",1,f+1,1}};
    nx_gd_entry plan[4];
    int warnings=0;
    FILE *log=tmpfile();
    char line[256];
    assert(log);
    assert(nx_gd_resolve(rows,4,mods,2,"bb",item,warn,&warnings,log,plan));
    assert(plan[0].value.number==60 && plan[1].value.number==20);
    assert(plan[2].value.number==1 && plan[3].value.drop_count==1 && warnings>=5);
    rewind(log); assert(fgets(line,sizeof line,log));
    assert(strcmp(line,"gamedata player.speed bb aa\n")==0); fclose(log);
    assert(nx_gd_resolve(rows,4,mods,2,NULL,item,warn,&warnings,NULL,plan));
    assert(plan[0].value.number==20 && plan[1].value.number==4);
    f[0]=(nx_gd_file)GD("[player]\nspeed=4\0speed=100");
    assert(nx_gd_resolve(rows,4,mods,1,NULL,item,warn,&warnings,NULL,plan));
    assert(!plan[0].changed && plan[0].value.number==10);
}
static void gd_v1_program(void)
{
    nx_gd_row row;
    nx_gd_binding binding;
    nx_gd_file f[] = {GD("[player]\njump_speed *= 1.5\n")};
    nx_gd_mod mod = {"alpha", 0, f, 1};
    double value = 0;
    assert(nx_gd_v1_key(0, &row, &binding) && !strcmp(binding.storage, "player.jump_speed"));
    assert(!nx_gd_v1_key((uint32_t)nx_gd_v1_count(), &row, &binding));
    nx_gd_program *p = nx_gd_compile(&row, 1, &mod, 1, NULL, NULL, NULL);
    assert(p && nx_gd_configured(p, 0) && !nx_gd_configured(p, 1));
    assert(nx_gd_evaluate(p, 0, 8, &value) == 1 && value == 12);
    assert(nx_gd_evaluate(p, 0, 18, &value) == 3 && value == 25);
    assert(!nx_gd_evaluate(p, 0, INFINITY, &value));
    nx_gd_program_free(p);
    row.max = 100;
    assert(!nx_gd_compile(&row, 1, &mod, 1, NULL, NULL, NULL));
    row.max = 25;
    row.key = "run_speed";
    assert(!nx_gd_compile(&row, 1, &mod, 1, NULL, NULL, NULL));
    assert(nx_gd_v1_key(145, &row, &binding) && binding.places && !binding.storage);
    assert(!strcmp(row.section, "gun_tool") && !strcmp(row.key, "damage"));
    assert(nx_gd_v1_key(146, &row, &binding) && row.type == NX_GD_I32);
    f[0] = (nx_gd_file)GD("[gun_tool]\nwait *= 1.55\n");
    p = nx_gd_compile(&row, 1, &mod, 1, NULL, NULL, NULL);
    assert(p && nx_gd_evaluate(p, 0, 21, &value) == NX_GD_APPLIED && value == 32);
    assert(nx_gd_evaluate(p, 0, 100, &value) == (NX_GD_APPLIED | NX_GD_CLAMPED) && value == 120);
    nx_gd_program_free(p);
}

static void gd_lines(void)
{
    nx_gd_row r={"player","speed",NX_GD_F32,0,100,{.number=10},1};
    nx_gd_file f[]={GD("[player]\nspeed = 20\njump = 7\fx\n"),GD("[player]\nspeed *= 2\nbad\rline\n"),
                    GD("[beast_x]\na=1\nb=2\nc=3\n")};
    nx_gd_mod m={"alpha",0,f,2};
    nx_gd_entry p; int warnings=0;
    assert(nx_gd_resolve(&r,1,&m,1,NULL,item,warn,&warnings,NULL,&p));
    assert(p.changed && p.value.number==40 && warnings==2);
    m.files=f+2; m.file_count=1; warnings=0;
    assert(nx_gd_resolve(&r,1,&m,1,NULL,item,warn,&warnings,NULL,&p) && !p.changed && warnings==1);
}
static void gd_cost(void)
{
    enum { ROWS=NX_GD_SCHEMA_MAX, LINES=NX_GD_LINES_MAX };
    static nx_gd_row rows[ROWS]; static char names[ROWS][16]; static nx_gd_entry plan[ROWS];
    static nx_gd_file files[NX_GD_FILES_MAX]; static unsigned char text[5u*LINES];
    nx_gd_mod m={"alpha",0,files,NX_GD_FILES_MAX};
    size_t i; int warnings=0; clock_t t;
    for(i=0;i<ROWS;i++) {
        snprintf(names[i],sizeof names[i],"s%zu",i);
        rows[i]=(nx_gd_row){names[i],"k",NX_GD_I32,0,9,{.number=1},(uint32_t)i};
    }
    memcpy(text,"[s0]\n",5);
    for(i=1;i<LINES;i++) memcpy(text+5*i,"zz=1\n",5);
    for(i=0;i<NX_GD_FILES_MAX;i++) files[i]=(nx_gd_file){text,sizeof text};
    t=clock();
    assert(nx_gd_resolve(rows,ROWS,&m,1,NULL,item,warn,&warnings,NULL,plan));
    assert(warnings==(int)(NX_GD_FILES_MAX*(LINES-1u)) && !plan[0].changed);
    assert((double)(clock()-t)<1.0*CLOCKS_PER_SEC);
    files[0]=(nx_gd_file)GD("[s4095]\nk=7\n[s12]\nk*=3\n");
    m.file_count=1;
    assert(nx_gd_resolve(rows,ROWS,&m,1,NULL,item,NULL,NULL,NULL,plan));
    assert(plan[4095].value.number==7 && plan[12].value.number==3 && !plan[13].changed);
}
static void campaigns(void)
{
    const char *levels[]={"first","last","ending"};
    nx_campaign_def c={"story","Story",0};
    nx_episode_def e={"ep","Epi;sode","story",levels,3};
    nx_map_def m={.id="first",.bgm="@music/tune",.sky="blue",.plane=1,.has_sun=1,.sun={1,2,3,4}};
    nx_campaign_mod mod={"alpha",&c,1,&e,1,&m,1};
    nx_registry *r=nx_registry_new();
    char text[4096]; size_t n;
    assert(r && nx_registry_add(r,&mod));
    assert(nx_registry_script(r,text,sizeof text,&n));
    assert(strcmp(text,"ADDCUSTOMEP \"Epi,sode\" \"alpha__first\"\nADDMAP alpha__first\nADDMAP alpha__last\nADDMAP ending\nSETMAPBGM alpha__first \"alpha__tune\"\nSETMAPSKY alpha__first \"blue\" plane\nSETMAPSUN alpha__first 1.0000 2.0000 3.0000 4.0000\n")==0);
    nx_registry_map_load(r,"alpha__first");
    assert(strcmp(nx_registry_active_campaign(r),"story")==0);
    assert(strcmp(nx_registry_next(r),"alpha__last")==0);
    assert(!nx_registry_set_next(r,"other","ending",1));
    assert(!nx_registry_set_next(r,"alpha","ending",0));
    assert(nx_registry_set_next(r,"alpha","ending",1));
    assert(strcmp(nx_registry_next(r),"ending")==0);
    nx_registry_map_load(r,"ending"); assert(nx_registry_active_mod(r));
    nx_registry_map_load(r,"base"); assert(!nx_registry_active_mod(r));
    mod.id="beta"; e.title="bad\"\nADDMAP x";
    assert(!nx_registry_add(r,&mod));
    nx_registry_free(r);
}
static void saves(void)
{
    char path[241];
    nx_save_context c={"alpha","story"};
    assert(nx_save_redirect(1,c,NX_SAVE_SLOT,"save/slot1.sav",path)==NX_SAVE_REDIRECTED);
    assert(strcmp(path,"modsaves/alpha/story/slot1.sav")==0);
    assert(nx_save_redirect(1,c,NX_SAVE_THUMBNAIL,"SAVE\\slot1.png",path)==NX_SAVE_REDIRECTED);
    assert(nx_save_redirect(1,c,NX_SAVE_TEMP,"tmp.sav",path)==NX_SAVE_REDIRECTED);
    assert(nx_save_redirect(1,c,NX_SAVE_PROGRESS,"progress.dat",path)==NX_SAVE_REDIRECTED);
    assert(nx_save_redirect(1,c,NX_SAVE_DEMO,"demo/a.dem",path)==NX_SAVE_REDIRECTED);
    assert(nx_save_redirect(1,c,NX_SAVE_DEMO,"demo/../a.dem",path)==NX_SAVE_REFUSED);
    assert(nx_save_redirect(1,c,NX_SAVE_SLOT,"save/CON.txt",path)==NX_SAVE_REFUSED);
    assert(nx_save_redirect(1,(nx_save_context){"../x","story"},NX_SAVE_SLOT,"save/a.sav",path)==NX_SAVE_REFUSED);
    assert(!nx_save_sidecar_path((nx_save_context){"alpha","../x"},1,0,path));
    assert(!nx_save_sidecar_path(c,-1,0,path));
    assert(nx_save_sidecar_path(c,1,1,path) && strcmp(path,"modsaves/alpha/story/slot1.mst")==0);
    assert(nx_store_path("alpha",NULL,path) && strcmp(path,"modsaves/alpha/store.dat")==0);
    assert(nx_save_redirect(1,(nx_save_context){0},NX_SAVE_SLOT,"save/a.sav",path)==NX_SAVE_REDIRECTED);
    assert(strcmp(path,"modsaves/_tainted/a.sav")==0);
    assert(nx_save_redirect(0,c,NX_SAVE_SLOT,"save/a.sav",path)==NX_SAVE_UNCHANGED);
}
static void stores(void)
{
    unsigned char b[512], snap[1024]; size_t n,k,i;
    nx_store_pair pair={ {.type=NX_STORE_STRING,.string={(const unsigned char *)"key",3}}, {.type=NX_STORE_NUMBER,.number=3} };
    nx_store_entry e={.key={(const unsigned char *)"x",1},.value={.type=NX_STORE_TABLE},.pairs=&pair,.pair_count=1};
    assert(nx_store_encode(&e,1,b,sizeof b,&n));
    assert(nx_store_validate(b,n));
    for(i=0;i<n;i++) assert(!nx_store_validate(b,i));
    nx_store_block block={"alpha",{b,n}}; nx_store_bytes found;
    assert(nx_snapshot_encode(&block,1,snap,sizeof snap,&k));
    assert(nx_snapshot_find(snap,k,1,"alpha",&found) && found.len==n && !memcmp(found.data,b,n));
    pair.value.number=INFINITY; assert(!nx_store_encode(&e,1,b,sizeof b,&n));
}
typedef struct { nx_gd_value values[3]; unsigned writes; } hook_state;
static int hook_read(void *ctx,uint32_t id,nx_gd_type type,nx_gd_value *value)
{
    hook_state *s=ctx;
    if(id>=3 || type!=NX_GD_I32) return 0;
    *value=s->values[id]; return 1;
}
static int hook_write(void *ctx,uint32_t id,nx_gd_type type,const nx_gd_value *value)
{
    hook_state *s=ctx;
    if(id>=3 || type!=NX_GD_I32) return 0;
    s->values[id]=*value; s->writes++; return 1;
}
static void schema_apply(void)
{
    nx_gd_row rows[]={{"player","count",NX_GD_I32,0,20,{.number=3},1}};
    nx_gd_file f[]={GD("[player]\ncount*=2.5\ncount*=1.5\n")};
    nx_gd_mod m={"alpha",1,f,1};
    nx_gd_entry p[1]; unsigned char ever[1]={0}; hook_state state={0};
    nx_gd_hooks h={&state,hook_read,hook_write};
    FILE *file=tmpfile(); char line[128];
    assert(file);
    state.values[1].number=5;
    assert(nx_gd_capture(rows,1,&h));
    assert(nx_gd_schema_write(file,rows,1)); rewind(file);
    assert(fgets(line,sizeof line,file) && fgets(line,sizeof line,file));
    assert(!strcmp(line,"player.count i32 0 20 5\n")); fclose(file);
    assert(nx_gd_resolve(rows,1,&m,1,"alpha",item,NULL,NULL,NULL,p));
    assert(p[0].value.number==18 && p[0].hook_id==1);
    assert(nx_gd_apply(rows,1,p,ever,0,&h) && state.writes==0);
    assert(nx_gd_apply(rows,1,p,ever,1,&h) && state.values[1].number==18 && ever[0]);
    assert(nx_gd_resolve(rows,1,&m,1,NULL,item,NULL,NULL,NULL,p));
    assert(nx_gd_apply(rows,1,p,ever,1,&h) && state.values[1].number==5 && state.writes==2);
    p[0].hook_id=2;
    assert(!nx_gd_apply(rows,1,p,ever,1,&h) && state.writes==2);
}
static void hostile_gd(void)
{
    nx_gd_row r={"player","value",NX_GD_F32,0,10,{.number=1},1};
    nx_gd_entry p; int warnings=0;
    nx_gd_file files[]={GD("[player]\nvalue=0x1p2\nvalue=1e9999\nvalue=inf\nvalue=3.5junk\nvalue=7\n[broken\nvalue=9\n"),
                        GD("[player]\nvalue=9\n#\xc0\xaf")};
    nx_gd_mod m={"alpha",0,files,2};
    assert(nx_gd_resolve(&r,1,&m,1,NULL,item,warn,&warnings,NULL,&p));
    assert(p.value.number==7 && warnings>=6);
    unsigned char *large=malloc(NX_GD_FILE_MAX+1u);
    assert(large);
    memset(large,'\n',NX_GD_FILE_MAX+1u);
    files[0]=(nx_gd_file){large,NX_GD_FILE_MAX+1u};
    files[1]=(nx_gd_file){large,NX_GD_LINES_MAX+1u};
    assert(nx_gd_resolve(&r,1,&m,1,NULL,item,warn,&warnings,NULL,&p) && !p.changed);
    m.file_count=17;
    assert(nx_gd_resolve(&r,1,&m,1,NULL,item,warn,&warnings,NULL,&p) && !p.changed);
    free(large);
    r.max=0.1; r.vanilla.number=0;
    files[0]=(nx_gd_file)GD("[player]\nvalue=2");
    m.file_count=1;
    assert(nx_gd_resolve(&r,1,&m,1,NULL,item,NULL,NULL,NULL,&p));
    assert(p.value.number<=0.1 && p.value.number>0.09);
}
static void registry_multiple(void)
{
    const char *a[]={"first","second","ending"}, *b[]={"third","ending"}, *c[]={"start","ending"};
    nx_campaign_def cds[]={{"story","Story",0},{"other","Other",0}};
    nx_episode_def eps[]={{"one","One","story",a,3},{"two","Two","other",b,2}};
    nx_episode_def other={"one","Another","story",c,2};
    nx_campaign_mod mod={"aa",cds,2,eps,2,NULL,0};
    nx_campaign_mod next={"bb",cds,1,&other,1,NULL,0};
    nx_registry *r=nx_registry_new(); char script[2048]; size_t n;
    assert(r && nx_registry_add(r,&mod) && nx_registry_add(r,&next));
    assert(nx_registry_script(r,script,sizeof script,&n));
    assert(strstr(script,"ADDCUSTOMEP \"Another\" \"bb__start\"\nADDMAP aa__first"));
    assert(!nx_registry_script(r,script,8,&n) && !script[0] && !n);
    nx_registry_map_load(r,"aa__first");
    assert(!nx_registry_next_override(r));
    assert(!nx_registry_set_next(r,"aa","missing",1));
    assert(nx_registry_set_next(r,"aa","third",1));
    assert(!strcmp(nx_registry_next_override(r),"aa__third"));
    nx_registry_map_load(r,"aa__third");
    assert(!nx_registry_next_override(r) && !strcmp(nx_registry_active_campaign(r),"other"));
    nx_registry_map_load(r,"bb__start");
    assert(!strcmp(nx_registry_active_mod(r),"bb") && !strcmp(nx_registry_next(r),"ending"));
    nx_registry_free(r);
}
static void paths_hostile(void)
{
    static const char *const bad[]={"../x","save/../a","save/a/./x","save/a:stream","save/a. ",
      "/save/x","C:/save/x","\\\\server\\save\\x","save/aux.png","save/a~1.txt","save/slot1.mst","save/store.dat","save/x?"};
    static const char *const ids[]={"../a","a/b","a\\b","a:b","_tainted","aa__bb","con","a"};
    char path[241]; size_t i; nx_save_context c={"alpha","story"};
    for(i=0;i<sizeof bad/sizeof *bad;i++)
        assert(nx_save_redirect(1,c,NX_SAVE_SLOT,bad[i],path)==NX_SAVE_REFUSED && !path[0]);
    for(i=0;i<sizeof ids/sizeof *ids;i++) {
        assert(!nx_save_sidecar_path((nx_save_context){ids[i],"story"},1,0,path));
        assert(!nx_store_path(ids[i],NULL,path));
    }
    assert(!nx_save_sidecar_path(c,INT64_MAX,0,path));
    assert(!nx_save_sidecar_path((nx_save_context){"alpha","con"},1,0,path));
    assert(!nx_save_sidecar_path((nx_save_context){NULL,"story"},1,0,path));
    assert(nx_save_redirect(1,c,NX_SAVE_SLOT,"SAVE/STORE.DAT.BAD",path)==NX_SAVE_REFUSED && !path[0]);
    assert(nx_store_path("alpha","story",path) && !strcmp(path,"modsaves/alpha/story/store.dat"));
    assert(!nx_store_path("alpha","../story",path));
    assert(nx_save_redirect(1,c,NX_SAVE_DEMO,"demo/a.dem",path)==NX_SAVE_REDIRECTED &&
        !strcmp(path,"modsaves/alpha/story/a.dem"));
}
static void metadata(void)
{
    const char *hash="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const char *other="1123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    nx_save_mod mod={"alpha","1.2.3"};
    nx_save_metadata m={{"alpha","story"},hash,1234,&mod,1,NULL};
    char text[512]; size_t n;
    assert(nx_save_metadata_write(&m,text,sizeof text,&n));
    assert(nx_save_metadata_check(text,n,hash,0)==NX_SIDECAR_MATCH);
    assert(nx_save_metadata_check(text,n,other,0)==NX_SIDECAR_REFUSE);
    assert(nx_save_metadata_check(text,n,other,1)==NX_SIDECAR_WARN);
    assert(nx_save_metadata_check(NULL,0,hash,0)==NX_SIDECAR_REFUSE);
    assert(nx_save_metadata_check(NULL,0,hash,1)==NX_SIDECAR_WARN);
    assert(nx_save_metadata_check(text,n-6,hash,0)==NX_SIDECAR_REFUSE);
    nx_save_mod now[]={{"alpha","1.2.4"},{"bravo","1.0.0"}}; char diff[80];
    assert(nx_save_metadata_difference(text,n,now,2,diff,sizeof diff));
    assert(!strcmp(diff,"needs alpha 1.2.3; made without bravo"));
    assert(nx_save_metadata_difference(text,n,&mod,1,diff,sizeof diff) && !diff[0]);
    assert(nx_save_metadata_difference(text,n,now,2,diff,8) && !strcmp(diff,"needs a"));
    assert(!nx_save_metadata_difference("bad",3,now,2,diff,sizeof diff) && !diff[0]);
    const char *first_mod=strstr(text,"mod = alpha");
    assert(first_mod);
    size_t header=(size_t)(first_mod-text);
    assert(nx_save_metadata_check(text,header,hash,0)==NX_SIDECAR_MATCH);
    assert(nx_save_metadata_check(text,header,other,0)==NX_SIDECAR_REFUSE);
    assert(!nx_save_metadata_difference(text,header,now,2,diff,sizeof diff) && !diff[0]);
    text[n-2]=0;
    assert(nx_save_metadata_check(text,n,hash,0)==NX_SIDECAR_REFUSE);
    m.context=(nx_save_context){0};
    assert(nx_save_metadata_write(&m,text,sizeof text,&n));
    assert(strstr(text,"campaign = none\n"));
    mod.version="65536.1.2"; assert(!nx_save_metadata_write(&m,text,sizeof text,&n));
}
static void visit_entry(void *ctx,const nx_store_entry *entry)
{
    unsigned *count=ctx;
    assert(entry->value.type==NX_STORE_STRING && entry->value.string.len==3);
    assert(entry->value.string.data[1]==0);
    ++*count;
}
static void hostile_stores(void)
{
    unsigned char buf[256],snap[512],bad[256]; size_t n,k,i;
    const unsigned char string[]={1,0,2};
    nx_store_entry e={.key={(const unsigned char *)"x",1},
        .value={.type=NX_STORE_STRING,.string={string,sizeof string}}};
    unsigned seen=0;
    assert(nx_store_encode(&e,1,buf,sizeof buf,&n));
    assert(nx_store_read(buf,n,visit_entry,&seen) && seen==1);
    memcpy(bad,buf,n); bad[4]=255; bad[5]=255;
    assert(!nx_store_read(bad,n,visit_entry,&seen) && seen==1);
    memcpy(bad,buf,n); bad[8]=0; assert(!nx_store_validate(bad,n));
    memcpy(bad,buf,n); bad[10]=99; assert(!nx_store_validate(bad,n));
    memcpy(bad,buf,n); bad[11]=255; bad[12]=255; assert(!nx_store_validate(bad,n));
    memcpy(bad,buf,n); bad[n]=0; assert(!nx_store_validate(bad,n+1));
    nx_store_block block={"alpha",{buf,n}}; nx_store_bytes found;
    assert(nx_snapshot_encode(&block,1,snap,sizeof snap,&k));
    for(i=1;i<k;i++) assert(!nx_snapshot_validate(snap,i,1));
    assert(nx_snapshot_find(snap,k,1,"beta",&found) && !found.data && !found.len);
    snap[0]=0; assert(!nx_snapshot_validate(snap,k,1));
    e.key=(nx_store_bytes){(const unsigned char *)"\xc0\xaf",2};
    assert(!nx_store_encode(&e,1,buf,sizeof buf,&n));
    e.key=(nx_store_bytes){(const unsigned char *)"x",1};
    e.value.string.len=NX_STORE_VALUE_MAX+1u;
    assert(!nx_store_encode(&e,1,buf,sizeof buf,&n));
}
typedef struct { char records[16][241]; size_t count; int fail_metadata; } io_trace;
static int record(io_trace *trace,const char *path)
{
    assert(trace->count<16 && !strncmp(path,"modsaves/",9));
    strcpy(trace->records[trace->count++],path); return 1;
}
static int remove_file(void *ctx,const char *path) { return record(ctx,path); }
static int write_temp(void *ctx,const char *path,const void *data,size_t n)
{
    io_trace *trace=ctx;
    assert(strstr(path,".tmp"));
    if(strstr(path,".mod.tmp")) {
        assert(data && n);
        if(trace->fail_metadata) return 0;
    }
    return record(trace,path);
}
static int replace_file(void *ctx,const char *from,const char *to)
{
    assert(!strncmp(from,"modsaves/",9));
    return record(ctx,to);
}
static void publishing(void)
{
    const char *hash="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    nx_save_metadata m={{"alpha","story"},hash,1234,NULL,0,NULL};
    io_trace trace={0};
    nx_save_io io={&trace,remove_file,write_temp,replace_file};
    unsigned char empty[8]; size_t n;
    assert(nx_store_encode(NULL,0,empty,sizeof empty,&n));
    assert(n==8 && !memcmp(empty,"NXS1\0\0\0\0",8));
    assert(nx_store_publish(&io,"alpha","story",empty,n));
    assert(trace.count==3 && !strcmp(trace.records[2],"modsaves/alpha/story/store.dat"));
    trace.count=0;
    assert(nx_store_quarantine(&io,"alpha","story"));
    assert(trace.count==1 && !strcmp(trace.records[0],"modsaves/alpha/story/store.dat.bad"));
    trace.count=0;
    assert(nx_save_publish(&io,&m,2,NULL,0));
    assert(trace.count==7 && !strcmp(trace.records[0],"modsaves/alpha/story/slot2.mod") &&
           !strcmp(trace.records[3],"modsaves/alpha/story/slot2.mst") &&
           !strcmp(trace.records[6],"modsaves/alpha/story/slot2.mod"));
    trace.count=0; trace.fail_metadata=1;
    assert(!nx_save_publish(&io,&m,2,NULL,0));
    assert(trace.count==6 && strstr(trace.records[5],".mod.tmp"));
}
static void registry_limits(void)
{
    nx_registry *r=nx_registry_new();
    const char *levels[]={"first","ending"};
    nx_campaign_def c={"story","Story",0};
    nx_episode_def e={"ep","Episode","story",levels,2};
    char id[16]; size_t i;
    nx_campaign_mod mod={id,&c,1,&e,1,NULL,0};
    assert(r);
    for(i=0;i<NX_CAMPAIGNS_MAX;i++) {
        snprintf(id,sizeof id,"mod%zu",i);
        assert(nx_registry_add(r,&mod));
    }
    strcpy(id,"overflow");
    assert(!nx_registry_add(r,&mod));
    nx_registry_map_load(r,"mod0__first");
    assert(!strcmp(nx_registry_active_mod(r),"mod0"));
    nx_registry_map_load(r,"overflow__first");
    assert(!nx_registry_active_mod(r));
    nx_registry_free(r);
}
static void episode_boundaries(void)
{
    nx_registry *registry = nx_registry_new();
    char names[65][8];
    const char *sequence[66];
    nx_campaign_def campaign = {"story", "Story", 0};
    nx_episode_def episode = {"chapter", "Chapter", "story", sequence, 65};
    nx_campaign_mod mod = {"alpha", &campaign, 1, &episode, 1, NULL, 0};
    for (unsigned i = 0; i < 65; ++i) {
        snprintf(names[i], sizeof names[i], "map%u", i);
        sequence[i] = names[i];
    }
    sequence[64] = "ending";
    assert(registry && nx_registry_add(registry, &mod));
    mod.id = "bravo";
    sequence[64] = names[64];
    sequence[65] = "ending";
    episode.map_count = 66;
    assert(!nx_registry_add(registry, &mod));
    episode.id = "ending";
    sequence[1] = "ending";
    episode.map_count = 2;
    assert(nx_registry_add(registry, &mod));
    nx_registry_free(registry);
}

static void registry_sun_range(void)
{
    const char *sequence[] = {"first","ending"};
    nx_campaign_def campaign = {"story","Story", 0};
    nx_episode_def ep = {"chapter","Chapter","story",sequence,2};
    nx_map_def map = {.id="first",.has_sun=1,.sun={1e40,0,0,1}};
    nx_campaign_mod mod = {"alpha",&campaign,1,&ep,1,&map,1};
    nx_registry *r = nx_registry_new();
    assert(r && !nx_registry_add(r,&mod));
    nx_registry_free(r);
}

static void music_names(void)
{
    static const char *const bad[][2]={{"com1",NULL},{NULL,"nul"},{"victim__x",NULL},{"@music/com1",NULL}};
    const char *levels[]={"first","ending"};
    nx_campaign_def c={"story","Story",0};
    nx_episode_def e={"ep","Episode","story",levels,2};
    nx_map_def m={.id="first",.bgm="@music/ending",.sky="@sky/ending"};
    nx_campaign_mod mod={"alpha",&c,1,&e,1,&m,1};
    nx_registry *r=nx_registry_new(); char text[1024]; size_t n,i;
    assert(r && nx_registry_add(r,&mod) && nx_registry_script(r,text,sizeof text,&n));
    assert(strstr(text,"SETMAPBGM alpha__first \"alpha__ending\"\nSETMAPSKY alpha__first \"alpha__ending\"\n"));
    mod.id="beta";
    for(i=0;i<sizeof bad/sizeof *bad;i++) {
        m.bgm=bad[i][0]; m.sky=bad[i][1];
        assert(!nx_registry_add(r,&mod));
    }
    m.bgm="zortch63"; m.sky=NULL;
    assert(nx_registry_add(r,&mod) && nx_registry_script(r,text,sizeof text,&n));
    assert(strstr(text,"SETMAPBGM beta__first \"zortch63\"\n"));
    mod.id="gamma"; m.sky="@sky/abcdefghijklmnopqrstuvwxyz123456";
    assert(nx_registry_add(r,&mod));
    mod.id="delta"; mod.map_count=2; mod.maps=(nx_map_def[]){m,{.id="spare",.bgm="zortch63"}};
    assert(nx_registry_add(r,&mod) && nx_registry_script(r,text,sizeof text,&n));
    assert(strstr(text,"delta__first") && !strstr(text,"delta__spare") && !strcmp(nx_registry_listed(r,"delta__first"),"delta__first"));
    nx_registry_free(r);
}
static void floors(void)
{
    static const char *good[]={"00000000_1","89abcdef_10","ffffffff_999999"};
    static const char *bad[]={"","floor","89abcdef","89abcdef_","89abcdef_0","89abcdef_01","89ABCDEF_1","89abcde_1","089abcdef_1",
        "89abcdef_1000000","89abcdef_99999999999","89abcdef_-1","89abcdef_+1","89abcdef_1 ","89abcdef_1x","89abcdef__1","89abcdeg_1","89abcdef_1/.."};
    static const uint32_t seeds[]={0,0x89abcdef,0xffffffff}, numbers[]={1,10,999999};
    uint32_t seed,number;
    char name[64];
    for (size_t i=0;i<3;++i) {
        assert(nx_floor_parse(good[i],&seed,&number) && seed==seeds[i] && number==numbers[i]);
        nx_floor_name("alpha",seed,number,name,sizeof name);
        assert(!strncmp(name,"alpha__",7) && !strcmp(name+7,good[i]));
    }
    for (size_t i=0;i<sizeof bad/sizeof *bad;++i) assert(!nx_floor_parse(bad[i],&seed,&number));
    assert(nx_floor_next(1)==2 && nx_floor_next(999998)==999999 && nx_floor_next(999999)==1);
    const char *levels[]={"floor","bonus","ending"},*other[]={"start","ending"};
    nx_campaign_def c[2]={{.id="down",.title="Down",.endless=1},{.id="up",.title="Up"}};
    nx_episode_def e[2]={{"down","Down","down",levels,3},{"up","Up","up",other,2}};
    nx_campaign_mod mod={"alpha",c,2,e,2,NULL,0}, plain={"beta",c+1,1,e+1,1,NULL,0};
    nx_registry *r=nx_registry_new();
    assert(r && nx_registry_add(r,&mod) && nx_registry_add(r,&plain));
    assert(!strcmp(nx_registry_floor(r,"alpha__floor",&seed,&number),"alpha") && !number);
    assert(!nx_registry_floor(r,"alpha__bonus",&seed,&number));
    assert(!strcmp(nx_registry_floor(r,"alpha__89abcdef_7",&seed,&number),"alpha") && seed==0x89abcdef && number==7);
    assert(!nx_registry_floor(r,"alpha__start",&seed,&number) && !nx_registry_floor(r,"beta__89abcdef_7",&seed,&number));
    assert(!nx_registry_floor(r,"gamma__89abcdef_7",&seed,&number) && !nx_registry_floor(r,"89abcdef_7",&seed,&number));
    assert(!strcmp(nx_registry_listed(r,"alpha__89abcdef_7"),"alpha__floor") && !strcmp(nx_registry_listed(r,"e1m1"),"e1m1"));
    nx_registry_map_load(r,"alpha__89abcdef_1");
    for (uint32_t i=2;i<40;++i) {
        const char *next=nx_registry_next_override(r);
        nx_floor_name("alpha",0x89abcdef,i,name,sizeof name);
        assert(next && !strcmp(next,name) && !strcmp(nx_registry_active_mod(r),"alpha") && !strcmp(nx_registry_active_campaign(r),"down"));
        nx_registry_map_load(r,name);
    }
    nx_registry_map_load(r,"alpha__89abcdef_999999");
    assert(!strcmp(nx_registry_next_override(r),"alpha__89abcdef_1"));
    nx_registry_map_load(r,"alpha__start");
    assert(!nx_registry_next_override(r) && !strcmp(nx_registry_active_campaign(r),"up"));
    nx_registry_map_load(r,"beta__89abcdef_7");
    assert(!nx_registry_active_mod(r) && !nx_registry_next_override(r));
    nx_registry_free(r);
}
static void snapshot_blocks(void)
{
    unsigned char a[64],b[64],snap[256]; size_t na,nb,k;
    nx_store_entry e={.key={(const unsigned char *)"x",1},.value={.type=NX_STORE_TRUE}};
    nx_store_block blocks[3]; nx_store_bytes found;
    assert(nx_store_encode(&e,1,a,sizeof a,&na));
    e.value.type=NX_STORE_FALSE;
    assert(nx_store_encode(&e,1,b,sizeof b,&nb));
    blocks[0]=(nx_store_block){"alpha",{a,na}}; blocks[1]=(nx_store_block){"beta",{b,nb}};
    assert(nx_snapshot_encode(blocks,2,snap,sizeof snap,&k));
    assert(nx_snapshot_validate(snap,k,2) && !nx_snapshot_validate(snap,k,1));
    assert(!nx_snapshot_find(snap,k,1,"beta",&found) && !found.len);
    snap[k-nb+3]='2';
    assert(!nx_snapshot_validate(snap,k,2));
    assert(nx_snapshot_find(snap,k,2,"alpha",&found) && found.len==na && !memcmp(found.data,a,na));
    assert(!nx_snapshot_find(snap,k,2,"beta",&found) && !found.data && !found.len);
    assert(nx_snapshot_find(snap,k,2,"gamma",&found) && !found.data && !found.len);
    blocks[2]=blocks[0];
    assert(!nx_snapshot_encode(blocks,3,snap,sizeof snap,&k));
    assert(nx_snapshot_encode(blocks,1,snap,sizeof snap,&k));
    memcpy(snap+k,snap,k);
    assert(!nx_snapshot_validate(snap,2*k,4) && !nx_snapshot_find(snap,2*k,4,"alpha",&found) && !nx_snapshot_find(snap,2*k,4,"beta",&found));
}
static void store_dups(void)
{
    unsigned char b[4096]; size_t n;
    nx_store_entry e[3]={{.key={(const unsigned char *)"a",1},.value={.type=NX_STORE_TRUE}},
                         {.key={(const unsigned char *)"b",1},.value={.type=NX_STORE_TRUE}},
                         {.key={(const unsigned char *)"a",1},.value={.type=NX_STORE_TRUE}}};
    nx_store_pair p[3]={{{.type=NX_STORE_NUMBER,.number=0.0},{.type=NX_STORE_TRUE}},
                        {{.type=NX_STORE_STRING,.string={(const unsigned char *)"0",1}},{.type=NX_STORE_TRUE}},
                        {{.type=NX_STORE_NUMBER,.number=-0.0},{.type=NX_STORE_TRUE}}};
    assert(!nx_store_encode(e,3,b,sizeof b,&n));
    e[2].key=(nx_store_bytes){(const unsigned char *)"ab",2};
    assert(nx_store_encode(e,3,b,sizeof b,&n));
    e[0].value.type=NX_STORE_TABLE; e[0].pairs=p; e[0].pair_count=3;
    assert(!nx_store_encode(e,3,b,sizeof b,&n));
    e[0].pair_count=2;
    assert(nx_store_encode(e,3,b,sizeof b,&n) && nx_store_validate(b,n));
}
static void store_cost(void)
{
    enum { KEYS=4096, BLOCKS=16 };
    static char keys[KEYS][62]; static nx_store_entry e[KEYS];
    static unsigned char body[NX_STORE_MAX];
    static nx_store_block many[NX_SNAPSHOT_BLOCKS_MAX]; static char many_ids[NX_SNAPSHOT_BLOCKS_MAX][24];
    nx_store_block blocks[BLOCKS]; char ids[BLOCKS][8]; nx_store_bytes found;
    unsigned char *snap; size_t n,k,i,cap=BLOCKS*(NX_STORE_MAX+37u); clock_t t;
    for(i=0;i<KEYS;i++) {
        memset(keys[i],'k',61); snprintf(keys[i]+57,5,"%04zu",i);
        e[i].key=(nx_store_bytes){(const unsigned char *)keys[i],61}; e[i].value.type=NX_STORE_FALSE;
    }
    assert(nx_store_encode(e,KEYS,body,sizeof body,&n) && n>250000u);
    for(i=0;i<BLOCKS;i++) {
        snprintf(ids[i],sizeof ids[i],"m%02zu",i);
        blocks[i]=(nx_store_block){ids[i],{body,n}};
    }
    snap=malloc(cap); assert(snap);
    t=clock();
    assert(nx_snapshot_encode(blocks,BLOCKS,snap,cap,&k));
    assert(nx_snapshot_validate(snap,k,BLOCKS));
    for(i=0;i<BLOCKS;i++) assert(nx_snapshot_find(snap,k,BLOCKS,ids[i],&found) && found.len==n);
    assert((double)(clock()-t)<1.0*CLOCKS_PER_SEC);
    assert(nx_store_encode(NULL,0,body,sizeof body,&n));
    for(i=0;i<NX_SNAPSHOT_BLOCKS_MAX;i++) {
        snprintf(many_ids[i],sizeof many_ids[i],"m%04zu",i);
        many[i]=(nx_store_block){many_ids[i],{body,n}};
    }
    assert(nx_snapshot_encode(many,NX_SNAPSHOT_BLOCKS_MAX,snap,cap,&k));
    t=clock();
    assert(nx_snapshot_validate(snap,k,NX_SNAPSHOT_BLOCKS_MAX) && !nx_snapshot_validate(snap,k,NX_SNAPSHOT_BLOCKS_MAX-1));
    assert(!nx_snapshot_validate(snap,0,NX_SNAPSHOT_BLOCKS_MAX+1) && nx_snapshot_validate(snap,0,0));
    for(i=0;i<NX_SNAPSHOT_BLOCKS_MAX;i++)
        assert(nx_snapshot_find(snap,k,NX_SNAPSHOT_BLOCKS_MAX,many_ids[i],&found) && found.len==n);
    assert((double)(clock()-t)<1.0*CLOCKS_PER_SEC);
    free(snap);
}
int main(void)
{
    gd_tests(); gd_v1_program(); schema_apply(); hostile_gd(); gd_lines(); gd_cost(); campaigns(); registry_multiple(); floors(); registry_limits();
    episode_boundaries(); registry_sun_range(); music_names();
    saves(); paths_hostile(); metadata(); stores(); hostile_stores(); publishing();
    snapshot_blocks(); store_dups(); store_cost();
    puts("data tests passed"); return 0;
}
