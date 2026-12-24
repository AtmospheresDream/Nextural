#include "nx_campaign.h"
#include "nx_data_internal.h"
#include <stdlib.h>
#include <stdio.h>
#include <stdarg.h>
#include <math.h>
#include <float.h>

typedef struct { char mod[33], id[25], title[49]; int endless; } campaign;
typedef struct { char id[59], title[49]; size_t campaign, start, count; } episode;
typedef struct {
    char name[59], bgm[67], sky[67], sun[513];
    int plane; size_t episode;
} map;
struct nx_registry {
    campaign campaigns[NX_CAMPAIGNS_MAX];
    episode episodes[NX_EPISODES_MAX];
    map maps[NX_MAPS_MAX];
    size_t nc, ne, nm;
    size_t active, current, pending;
    int ending, branch_ending;
    char below[59];
};
#define NONE SIZE_MAX
int nx_namespace(const char *mod,const char *name,char out[59])
{
    if(!out) return 0;
    out[0]=0;
    if(!nx_data_mod_id(mod) || !nx_data_local(name)) return 0;
    if(!strcmp(name,"ending")) strcpy(out,"ending");
    else snprintf(out,59,"%s__%s",mod,name);
    return 1;
}
void nx_floor_name(const char *mod,uint32_t seed,uint32_t number,char *out,size_t cap)
{ snprintf(out,cap,"%s__%08x_%u",mod,(unsigned)seed,(unsigned)number); }
uint32_t nx_floor_next(uint32_t number) { return number<NX_FLOOR_MAX?number+1:1; }
int nx_floor_parse(const char *local,uint32_t *seed,uint32_t *number)
{
    uint32_t s=0,n=0; int i;
    for(i=0;i<8;i++) {
        char c=local[i];
        if(!((c>='0' && c<='9') || (c>='a' && c<='f'))) return 0;
        s=s<<4|(uint32_t)(c<='9'?c-'0':c-'a'+10);
    }
    if(local[8]!='_' || local[9]=='0') return 0;
    for(i=9;local[i];i++) {
        if(local[i]<'0' || local[i]>'9') return 0;
        n=n*10+(uint32_t)(local[i]-'0');
        if(n>NX_FLOOR_MAX) return 0;
    }
    if(!n) return 0;
    *seed=s; *number=n;
    return 1;
}
nx_registry *nx_registry_new(void)
{
    nx_registry *r=calloc(1,sizeof *r);
    if(r) r->active=r->current=r->pending=NONE;
    return r;
}
void nx_registry_free(nx_registry *r) { free(r); }
static int title(const char *s)
{
    size_t i,n;
    if(!s || !(n=strlen(s)) || n>48) return 0;
    for(i=0;i<n;i++) if((unsigned char)s[i]<32 || (unsigned char)s[i]>126 || s[i]=='"' || s[i]=='\\') return 0;
    return 1;
}
static int music_sky(const char *mod,const char *s,const char *prefix,char out[67])
{
    char path[NX_VFS_PATH_MAX+1]; size_t i,n; int namespaced=0;
    out[0]=0;
    if(!s) return 1;
    if(!strncmp(s,prefix,strlen(prefix))) { s+=strlen(prefix); namespaced=1; }
    n=strlen(s);
    if(!n || n>32) return 0;
    for(i=0;i<n;i++) if(!((s[i]>='a' && s[i]<='z') || (s[i]>='0' && s[i]<='9') || s[i]=='_')) return 0;
    if(namespaced) {
        if(*s=='_' || strstr(s,"__") || nx_vfs_path_normalize(s,n,0,path)!=NX_VFS_OK) return 0;
        snprintf(out,67,"%s__%s",mod,s);
    } else {
        if(strstr(s,"__") || nx_vfs_path_normalize(s,n,0,path)!=NX_VFS_OK) return 0;
        strcpy(out,s);
    }
    return 1;
}
static int settings(map *m,const nx_map_def *d,const char *mod)
{
    size_t i; int n;
    if(!music_sky(mod,d->bgm,"@music/",m->bgm) || !music_sky(mod,d->sky,"@sky/",m->sky) ||
       (d->plane && !d->sky)) return 0;
    m->plane=!!d->plane;
    if(d->has_sun) {
        for(i=0;i<4;i++) if(!nx_data_finite(d->sun[i]) || fabs(d->sun[i])>FLT_MAX) return 0;
        n=snprintf(m->sun,sizeof m->sun,"%.4f %.4f %.4f %.4f",d->sun[0],d->sun[1],d->sun[2],d->sun[3]);
        if(n<0 || (uint64_t)n+strlen(m->name)+12u>512u) return 0;
        for(i=0;m->sun[i];i++) if((m->sun[i]<'0' || m->sun[i]>'9') && m->sun[i]!='.' && m->sun[i]!='-' && m->sun[i]!=' ') return 0;
    }
    return 1;
}
int nx_registry_add(nx_registry *r,const nx_campaign_mod *mod)
{
    size_t i,j,k,nc,ne,nm,owner; unsigned char used[NX_MAPS_MAX]={0};
    if(!r || !mod || !nx_data_mod_id(mod->id) ||
       mod->campaign_count>NX_CAMPAIGNS_MAX-r->nc || mod->episode_count>NX_EPISODES_MAX-r->ne ||
       mod->map_count>NX_MAPS_MAX || (mod->campaign_count && !mod->campaigns) ||
       (mod->episode_count && !mod->episodes) || (mod->map_count && !mod->maps)) return 0;
    nc=r->nc; ne=r->ne; nm=r->nm;
    for(i=0;i<nc;i++) if(!strcmp(r->campaigns[i].mod,mod->id)) return 0;
    for(i=0;i<mod->campaign_count;i++) {
        const nx_campaign_def *d=mod->campaigns+i;
        if(!nx_data_local(d->id) || !title(d->title)) return 0;
        for(j=0;j<i;j++) if(!strcmp(d->id,mod->campaigns[j].id)) return 0;
        strcpy(r->campaigns[nc+i].mod,mod->id);
        strcpy(r->campaigns[nc+i].id,d->id);
        strcpy(r->campaigns[nc+i].title,d->title);
        r->campaigns[nc+i].endless=d->endless;
    }
    for(i=0;i<mod->map_count;i++) {
        if(!nx_data_local(mod->maps[i].id) || !strcmp(mod->maps[i].id,"ending")) return 0;
        for(j=0;j<i;j++) if(!strcmp(mod->maps[i].id,mod->maps[j].id)) return 0;
    }
    for(i=0;i<mod->episode_count;i++) {
        const nx_episode_def *d=mod->episodes+i;
        episode *e=&r->episodes[ne+i];
        if(!nx_data_local(d->id) || !d->campaign || !title(d->title) || !d->maps ||
           d->map_count<2 || d->map_count-1>NX_EPISODE_MAPS_MAX ||
           !d->maps[d->map_count-1] || strcmp(d->maps[d->map_count-1],"ending") ||
           d->map_count-1>NX_MAPS_MAX-nm) return 0;
        for(j=0;j<i;j++) if(!strcmp(d->id,mod->episodes[j].id)) return 0;
        for(owner=0;owner<mod->campaign_count;owner++)
            if(!strcmp(d->campaign,mod->campaigns[owner].id)) break;
        if(owner==mod->campaign_count) return 0;
        snprintf(e->id,sizeof e->id,"%s__%s",mod->id,d->id);
        strcpy(e->title,d->title);
        for(char *c=e->title;*c;c++) if(*c==';') *c=',';
        e->campaign=nc+owner; e->start=nm; e->count=d->map_count-1;
        for(j=0;j<e->count;j++) {
            map *m=&r->maps[nm];
            memset(m,0,sizeof *m);
            if(!nx_namespace(mod->id,d->maps[j],m->name) || !strcmp(m->name,"ending")) return 0;
            for(k=0;k<nm;k++) if(!strcmp(r->maps[k].name,m->name)) return 0;
            m->episode=ne+i;
            for(k=0;k<mod->map_count;k++) if(!strcmp(mod->maps[k].id,d->maps[j])) {
                if(!settings(m,mod->maps+k,mod->id)) return 0;
                used[k]=1; break;
            }
            ++nm;
        }
    }
    for(i=0;i<mod->campaign_count;i++) {
        for(j=0;j<mod->episode_count;j++) if(r->episodes[ne+j].campaign==nc+i) break;
        if(j==mod->episode_count) return 0;
    }
    for(i=0;i<mod->map_count;i++) if(!used[i]) return 0;
    r->nc+=mod->campaign_count; r->ne+=mod->episode_count; r->nm=nm;
    return 1;
}
static int emit(char *out,size_t cap,size_t *pos,const char *fmt,...)
{
    char line[514]; int n; va_list ap;
    va_start(ap,fmt); n=vsnprintf(line,sizeof line,fmt,ap); va_end(ap);
    if(n<1 || n>513 || (uint64_t)*pos+(uint64_t)n>=cap ||
       (uint64_t)*pos+(uint64_t)n>1048576u) return 0;
    memcpy(out+*pos,line,(size_t)n); *pos+=(size_t)n; out[*pos]=0;
    return 1;
}
int nx_registry_script(const nx_registry *r,char *out,size_t cap,size_t *len)
{
    size_t i,j,p=0;
    if(len) *len=0;
    if(!r || !out || !cap || !len) return 0;
    out[0]=0;
    for(i=0;i<r->ne;i++) if(!emit(out,cap,&p,"ADDCUSTOMEP \"%s\" \"%s\"\n",r->episodes[i].title,r->maps[r->episodes[i].start].name)) goto fail;
    for(i=0;i<r->ne;i++) {
        for(j=0;j<r->episodes[i].count;j++) if(!emit(out,cap,&p,"ADDMAP %s\n",r->maps[r->episodes[i].start+j].name)) goto fail;
        if(!emit(out,cap,&p,"ADDMAP ending\n")) goto fail;
    }
    for(i=0;i<r->nm;i++) {
        const map *m=&r->maps[i];
        if(*m->bgm && !emit(out,cap,&p,"SETMAPBGM %s \"%s\"\n",m->name,m->bgm)) goto fail;
        if(*m->sky && !emit(out,cap,&p,"SETMAPSKY %s \"%s\"%s\n",m->name,m->sky,m->plane?" plane":"")) goto fail;
        if(*m->sun && !emit(out,cap,&p,"SETMAPSUN %s %s\n",m->name,m->sun)) goto fail;
    }
    *len=p; return 1;
fail:
    out[0]=0; return 0;
}
static size_t entrance(const nx_registry *r,const char *name,uint32_t *seed,uint32_t *number)
{
    size_t i,n; const char *split=name?strstr(name,"__"):NULL;
    *seed=*number=0;
    if(!r || !split) return NONE;
    n=(size_t)(split-name);
    for(i=0;i<r->nm;i++) {
        const campaign *c=&r->campaigns[r->episodes[r->maps[i].episode].campaign];
        if(!c->endless || strlen(c->mod)!=n || strncmp(c->mod,name,n)) continue;
        if(!strcmp(r->maps[i].name,name) || nx_floor_parse(split+2,seed,number)) return i;
    }
    return NONE;
}
const char *nx_registry_floor(const nx_registry *r,const char *name,uint32_t *seed,uint32_t *number)
{
    size_t i=entrance(r,name,seed,number);
    return i==NONE?NULL:r->campaigns[r->episodes[r->maps[i].episode].campaign].mod;
}
const char *nx_registry_listed(const nx_registry *r,const char *name)
{
    uint32_t seed,number; size_t i=entrance(r,name,&seed,&number);
    return i==NONE?name:r->maps[i].name;
}
void nx_registry_map_load(nx_registry *r,const char *name)
{
    size_t i; uint32_t seed,number;
    if(!r) return;
    r->pending=NONE; r->branch_ending=0; r->current=NONE; r->below[0]=0;
    r->ending=name && !strcmp(name,"ending");
    if(r->ending) return;
    r->active=NONE;
    if((i=entrance(r,name,&seed,&number))!=NONE && number) {
        r->current=i; r->active=r->episodes[r->maps[i].episode].campaign;
        nx_floor_name(r->campaigns[r->active].mod,seed,nx_floor_next(number),r->below,sizeof r->below);
        return;
    }
    for(i=0;name && i<r->nm;i++) if(!strcmp(name,r->maps[i].name)) {
        r->current=i; r->active=r->episodes[r->maps[i].episode].campaign; return;
    }
}
const char *nx_registry_active_mod(const nx_registry *r)
{ return r && r->active!=NONE?r->campaigns[r->active].mod:NULL; }
const char *nx_registry_active_campaign(const nx_registry *r)
{ return r && r->active!=NONE?r->campaigns[r->active].id:NULL; }
int nx_registry_set_next(nx_registry *r,const char *caller,const char *name,int verified)
{
    char full[59]; const char *mod=nx_registry_active_mod(r); size_t i;
    if(!verified || !mod || !caller || strcmp(caller,mod) || r->current==NONE ||
       !nx_namespace(mod,name,full)) return 0;
    if(!strcmp(full,"ending")) { r->branch_ending=1; r->pending=NONE; return 1; }
    for(i=0;i<r->nm;i++) if(!strcmp(r->maps[i].name,full)) {
        r->branch_ending=0; r->pending=i; return 1;
    }
    return 0;
}
const char *nx_registry_next(const nx_registry *r)
{
    const episode *e;
    if(!r || r->current==NONE) return NULL;
    if(r->branch_ending) return "ending";
    if(r->pending!=NONE) return r->maps[r->pending].name;
    if(r->below[0]) return r->below;
    e=&r->episodes[r->maps[r->current].episode];
    return r->current+1<e->start+e->count?r->maps[r->current+1].name:"ending";
}
const char *nx_registry_next_override(const nx_registry *r)
{
    if(!r || r->current==NONE) return NULL;
    if(r->branch_ending) return "ending";
    return r->pending!=NONE?r->maps[r->pending].name:r->below[0]?r->below:NULL;
}
