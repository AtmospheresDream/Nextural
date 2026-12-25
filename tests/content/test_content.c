#include "nx_content.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct sample {
    const char *path;
    unsigned char bytes[256];
    size_t len;
    nx_content_err result;
} sample;

static void le32(unsigned char *p, uint32_t x)
{
    for (unsigned i = 0; i < 4; ++i) p[i] = (unsigned char)(x >> (8 * i));
}

static void lef32(unsigned char *p, float x)
{
    uint32_t bits;
    memcpy(&bits, &x, 4);
    le32(p, bits);
}

static void be32(unsigned char *p, uint32_t x)
{
    for (unsigned i = 0; i < 4; ++i) p[i] = (unsigned char)(x >> (8 * (3 - i)));
}

static int fail_alloc;
void *__real_malloc(size_t n);
void *__wrap_malloc(size_t n)
{
    return fail_alloc ? NULL : __real_malloc(n);
}

static uint32_t state = 123456789;
static uint32_t rng(void)
{
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    return state;
}

static nx_content_err check(const char *path, const void *p, size_t n)
{
    nx_content_script out = {0};
    nx_content_err e = nx_content_check(path, strlen(path), p, n, "demo", &out, NULL, NULL);
    nx_content_script_free(&out);
    return e;
}

static void text_sample(sample *s, const char *str)
{
    s->len = strlen(str);
    memcpy(s->bytes, str, s->len);
}

static uint32_t png_crc(const unsigned char *p,size_t n)
{
    uint32_t crc=UINT32_MAX;
    for(size_t i=0;i<n;++i) {
        crc^=p[i];
        for(unsigned j=0;j<8;++j) crc=(crc>>1)^((crc&1)?UINT32_C(3988292384):0);
    }
    return ~crc;
}

static size_t png_chunk(unsigned char *p,const char *type,const unsigned char *body,uint32_t n)
{
    be32(p,n); memcpy(p+4,type,4);
    if(n) memcpy(p+8,body,n);
    be32(p+8+n,png_crc(p+4,(size_t)n+4));
    return (size_t)n+12;
}

static void init_samples(sample *s)
{
    unsigned char *p = s[0].bytes;
    static const unsigned char signature[] = {137,80,78,71,13,10,26,10};
    memcpy(p, signature, sizeof signature);
    {
        unsigned char ihdr[13]={0};
        unsigned char zlib[16]={120,1,1,5,0,250,255,0,0,0,0,0,0,5,0,1};
        size_t i=8;
        be32(ihdr,1); be32(ihdr+4,1); ihdr[8]=8; ihdr[9]=6;
        i+=png_chunk(p+i,"IHDR",ihdr,13);
        i+=png_chunk(p+i,"IDAT",zlib,sizeof zlib);
        i+=png_chunk(p+i,"IEND",NULL,0);
        s[0].len=i;
    }
    static const unsigned char tune[] = {
        79,103,103,83,0,2,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
        1,30,1,118,111,114,98,105,115,0,0,0,0,1,68,172,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,134,1,79,103,103,83,0,0,0,0,0,0,0,0,0,0,0,0,
        0,0,1,0,0,0,0,0,0,0,2,16,74,3,118,111,114,98,105,115,0,0,0,0,
        0,0,0,0,1,5,118,111,114,98,105,115,1,66,67,86,1,0,2,0,0,0,0,
        66,67,86,2,0,2,0,0,0,16,0,0,0,0,0,0,0,0,163,0,0,0,32,0,32,
        0,8,160,20,0,0,0,0,0,64,0,0,16,0,0,0,0,68,0,0,0,0,0,0,0,0,
        0,0,0,0,128,79,103,103,83,0,4,64,0,0,0,0,0,0,0,0,0,0,0,2,0,
        0,0,0,0,0,0,3,3,3,3,34,147,5,34,147,5,34,147,5
    };
    memcpy(s[1].bytes,tune,sizeof tune); s[1].len=sizeof tune;
    p=s[2].bytes;
    memcpy(p,"RIFF",4); le32(p+4,38); memcpy(p+8,"WAVEfmt ",8);
    le32(p+16,16); p[20]=1; p[22]=1; le32(p+24,8000);
    le32(p+28,8000); p[32]=1; p[34]=8; memcpy(p+36,"data",4);
    le32(p+40,1); s[2].len=46;
    p=s[3].bytes;
    memcpy(p,"mdx4vec",7); le32(p+32,1); memcpy(p+36,"Door",4);
    le32(p+68,1); le32(p+72,3);
    lef32(p+92,64); lef32(p+96,32);
    le32(p+152,1); le32(p+156,2);
    lef32(p+192,64); lef32(p+228,32); s[3].len=256;
    p=s[4].bytes;
    memcpy(p,"vecpath3",8); le32(p+32,1); memcpy(p+36,"Door",4);
    le32(p+68,1); s[4].len=136;
    for (size_t i=5;i<9;++i) text_sample(&s[i], "\xef\xbb\xbf<root a=\"b\"><node/></root>");
    text_sample(&s[7], "<xfont image='o.png' w='512' h='512' size='32' ascent='25' descent='-6' linegap='0'>"
        "<char c='32' x='1' y='1' w='16' h='16' ox='-8' oy='-8' addx='9' /></xfont>");
    for (size_t i=9;i<12;++i) text_sample(&s[i], "hello \xc3\xa9");
    text_sample(&s[12], "ADDMAP demo__room\n");
    memcpy(s[13].bytes,s[3].bytes+68,188); s[13].len=188;
    p=s[14].bytes;
    memcpy(p,"SKELBINF004",11); le32(p+12,1); le32(p+16,1);
    le32(p+40,0xffffffffu); lef32(p+72,1);
    memcpy(p+112,"SKINPAR",7); le32(p+144,1); lef32(p+164,1); s[14].len=180;
    p=s[15].bytes;
    memcpy(p,"BAX003_2013",11); le32(p+12,1); le32(p+16,1); lef32(p+60,1); s[15].len=76;
}

static void sample_trials(sample *s)
{
    nx_content_err e = check(s->path,s->bytes,s->len);
    if (e != s->result) fprintf(stderr,"%s: got %s, expected %s\n",s->path,
        nx_content_strerror(e),nx_content_strerror(s->result));
    assert(e == s->result);
    for (size_t i=0;i<s->len;++i) {
        unsigned char *p=malloc(i?i:1);
        assert(p); memcpy(p,s->bytes,i);
        e=check(s->path,p,i);
        if (s->result==NX_CONTENT_OK &&
            (strstr(s->path,".png") || strstr(s->path,".ogg") || strstr(s->path,".wav") ||
             strstr(s->path,".mdv4") || strstr(s->path,".mdx4") ||
             strstr(s->path,".xskb") || strstr(s->path,".xska") || strstr(s->path,".pbin") ||
             strstr(s->path,".surf") || strstr(s->path,".zone") ||
             strstr(s->path,".xfnt") || strstr(s->path,".xms"))) assert(e!=NX_CONTENT_OK);
        free(p);
    }
    for (unsigned j=0;j<20000;++j) {
        size_t n = (j%4==0)?rng()%(s->len+1):s->len;
        unsigned char *p=malloc(n?n:1);
        assert(p); memcpy(p,s->bytes,n);
        if(n) for(unsigned k=0;k<1+rng()%4;++k) p[rng()%n]=(unsigned char)rng();
        (void)check(s->path,p,n);
        free(p);
    }
}

typedef struct log_state { uint64_t count, last; nx_content_err reason; } log_state;
static void log_drop(void *ctx,uint64_t line,nx_content_err reason)
{
    log_state *log=ctx;
    assert(line>=log->last);
    log->last=line; ++log->count; log->reason=reason;
}

static void script_case_mod(const char *mod,const char *source,const char *expected,uint64_t drops)
{
    nx_content_script out={0};
    log_state log={0};
    assert(nx_content_filter(source,strlen(source),mod,&out,log_drop,&log)==NX_CONTENT_OK);
    assert(out.len==strlen(expected) && !memcmp(out.data,expected,out.len));
    assert(out.data[out.len]==0 && log.count==drops);
    nx_content_script_free(&out);
}
static void script_case(const char *source,const char *expected,uint64_t drops)
{
    script_case_mod("demo",source,expected,drops);
}

static void expect(const char *path,const char *data,nx_content_err e)
{
    nx_content_err got=check(path,data,strlen(data));
    if(got!=e) fprintf(stderr,"%s: got %s, expected %s\n",path,nx_content_strerror(got),nx_content_strerror(e));
    assert(got==e);
}

static void mutate_byte(const sample *s,size_t at,unsigned char byte,nx_content_err e)
{
    unsigned char p[256];
    memcpy(p,s->bytes,s->len);
    p[at]=byte;
    nx_content_err got=check(s->path,p,s->len);
    if(got!=e) fprintf(stderr,"%s byte %zu: got %s, expected %s\n",s->path,at,nx_content_strerror(got),nx_content_strerror(e));
    assert(got==e);
}

static void binary_rejections(sample *s)
{
    mutate_byte(&s[0],0,0,NX_CONTENT_E_MAGIC);
    mutate_byte(&s[0],8,255,NX_CONTENT_E_FRAME);
    mutate_byte(&s[0],12,'X',NX_CONTENT_E_HEADER);
    mutate_byte(&s[0],18,33,NX_CONTENT_E_DIMENSION);
    mutate_byte(&s[0],25,5,NX_CONTENT_E_HEADER);
    mutate_byte(&s[0],s[0].len-8,'X',NX_CONTENT_E_HEADER);
    mutate_byte(&s[1],0,'X',NX_CONTENT_E_MAGIC);
    mutate_byte(&s[1],26,255,NX_CONTENT_E_FRAME);
    mutate_byte(&s[1],27,255,NX_CONTENT_E_FRAME);
    mutate_byte(&s[1],4,1,NX_CONTENT_E_HEADER);
    mutate_byte(&s[1],5,0,NX_CONTENT_E_HEADER);
    mutate_byte(&s[1],111,0,NX_CONTENT_E_HEADER);
    mutate_byte(&s[1],207,1,NX_CONTENT_E_FRAME);
    mutate_byte(&s[1],39,3,NX_CONTENT_E_AUDIO);
    mutate_byte(&s[1],41,0,NX_CONTENT_E_AUDIO);
    mutate_byte(&s[2],0,'X',NX_CONTENT_E_MAGIC);
    mutate_byte(&s[2],4,255,NX_CONTENT_E_FRAME);
    mutate_byte(&s[2],16,255,NX_CONTENT_E_FRAME);
    mutate_byte(&s[2],12,'X',NX_CONTENT_E_HEADER);
    mutate_byte(&s[2],20,2,NX_CONTENT_E_AUDIO);
    mutate_byte(&s[2],34,24,NX_CONTENT_E_AUDIO);
    mutate_byte(&s[2],32,0,NX_CONTENT_E_AUDIO);
    mutate_byte(&s[3],0,'X',NX_CONTENT_E_MAGIC);
    mutate_byte(&s[3],33,255,NX_CONTENT_E_COUNT);
    mutate_byte(&s[3],71,255,NX_CONTENT_E_COUNT);
    mutate_byte(&s[3],75,255,NX_CONTENT_E_COUNT);
    mutate_byte(&s[3],95,127,NX_CONTENT_E_DIMENSION);
    mutate_byte(&s[3],156,3,NX_CONTENT_E_COUNT);
    mutate_byte(&s[3],195,67,NX_CONTENT_E_DIMENSION);
    mutate_byte(&s[4],7,'9',NX_CONTENT_E_MAGIC);
    mutate_byte(&s[4],68,0,NX_CONTENT_E_COUNT);
    mutate_byte(&s[4],68,2,NX_CONTENT_E_FRAME);
    mutate_byte(&s[4],69,17,NX_CONTENT_E_COUNT);
    mutate_byte(&s[4],75,127,NX_CONTENT_E_DIMENSION);
}

static void mover_script(const sample *meshes)
{
    static const char source[]="# comment\nfunc \"setMover\"\nSETMSKIN Door rust 0 0 1\n"
        "SETMSKIN Gate rust 0 0 1\nSETMSKIN Door rust 1 0 2\nSETMSKIN Door ../a 1 0 1;quit\nendfunc\n";
    static const char wanted[]="\nfunc \"setMover\"\nSETMSKIN Door rust 0 0 1\nendfunc\n";
    nx_content_script out={0};
    log_state log={0};
    assert(nx_content_mover(source,strlen(source),meshes->bytes,meshes->len,"demo",&out,log_drop,&log)==NX_CONTENT_OK);
    assert(out.len==strlen(wanted) && !memcmp(out.data,wanted,out.len) && log.count==4);
    nx_content_script_free(&out);
    log=(log_state){0};
    assert(nx_content_mover(source,strlen(source),NULL,0,"demo",&out,log_drop,&log)==NX_CONTENT_OK);
    assert(log.count==5);
    nx_content_script_free(&out);
    assert(nx_content_mover(source,strlen(source),meshes->bytes,100,"demo",&out,log_drop,&log)==NX_CONTENT_E_FRAME && !out.data);
    assert(nx_content_mover("quit",4,NULL,1,"demo",&out,log_drop,&log)==NX_CONTENT_E_ARG);
    assert(nx_content_mover("quit",4,NULL,0,"demo",NULL,log_drop,&log)==NX_CONTENT_E_ARG);
}

static void zone_belts(const sample *meshes)
{
    char zone[]="<vecsurf>\n<zone spec='mover' type='conveyor' name='Door'/>\n"
        "<zone spec='mover' type='conveyor' name='none'/></vecsurf>";
    static const char wanted[]="<vecsurf>\n<zone spec='mover' type='conveyor' name='Door'/>\n"
        "<zone spec='_____' type='________' name='none'/></vecsurf>";
    log_state log={0};
    assert(nx_content_zone(zone,strlen(zone),meshes->bytes,meshes->len,log_drop,&log)==NX_CONTENT_OK);
    assert(!strcmp(zone,wanted) && log.count==1 && log.last==3 && log.reason==NX_CONTENT_E_MESH);
    assert(nx_content_zone(zone,strlen(zone),NULL,0,NULL,NULL)==NX_CONTENT_OK && strcmp(zone,wanted));
    assert(nx_content_zone(zone,3,NULL,0,NULL,NULL)==NX_CONTENT_E_XML);
    assert(nx_content_zone(NULL,1,NULL,0,NULL,NULL)==NX_CONTENT_E_ARG);
}

static void xml_rejections(void)
{
    char depth[9*65+1];
    size_t at=0;
    unsigned char *many=malloc(4000007);
    assert(many);
    expect("a.surf","<?xml version=\"1.0\" encoding=\"UTF-8\"?><x a='a&amp;b'><!-- note --><![CDATA[data]]></x>",NX_CONTENT_OK);
    expect("a.zone","<a><b></a></b>",NX_CONTENT_E_XML);
    expect("a.zone","<a x='x' x='y'/>",NX_CONTENT_E_XML);
    expect("a.zone","<a/><b/>",NX_CONTENT_E_XML);
    expect("a.zone","<a>&unknown;</a>",NX_CONTENT_E_XML);
    expect("a.zone","<a>]]></a>",NX_CONTENT_E_XML);
    expect("a.zone","<a><!-- x -- y --></a>",NX_CONTENT_E_XML);
    expect("a.zone","<a x='<'/>",NX_CONTENT_E_XML);
    expect("a.zone","<a x='z'y='z'/>",NX_CONTENT_E_XML);
    expect("a.xfnt","<!DOCTYPE x><x/>",NX_CONTENT_E_XML_DECL);
    expect("a.xms","<!ENTITY x 'z'><x/>",NX_CONTENT_E_XML_DECL);
    expect("a.xms","<x><!-- <!DOCTYPE x> --></x>",NX_CONTENT_E_XML_DECL);
    expect("a.xms","<?xml version='1.0' encoding='UTF-16'?><x/>",NX_CONTENT_E_XML_DECL);
    expect("a.xms","<a>\xc0\x80</a>",NX_CONTENT_E_UTF8);
    expect("a.xms","<a>\x01</a>",NX_CONTENT_E_XML);
    expect("a.xms","<a>\xef\xbf\xbf</a>",NX_CONTENT_E_XML);
    assert(check("a.surf","<x>\0</x>",8)==NX_CONTENT_E_NUL);
    for(unsigned i=0;i<64;++i) { memcpy(depth+at,"<a>",3); at+=3; }
    for(unsigned i=0;i<64;++i) { memcpy(depth+at,"</a>",4); at+=4; }
    assert(check("a.zone",depth,at)==NX_CONTENT_OK);
    memmove(depth+3,depth,at); memcpy(depth,"<a>",3); at+=3;
    memcpy(depth+at,"</a>",4); at+=4;
    assert(check("a.zone",depth,at)==NX_CONTENT_E_DEPTH);
    memcpy(many,"<a>",3);
    for(size_t i=0;i<1000000;++i) memcpy(many+3+i*4,"<b/>",4);
    memcpy(many+3+999999*4,"</a>",4);
    assert(check("a.zone",many,3+999999*4+4)==NX_CONTENT_OK);
    memcpy(many+3+999999*4,"<b/></a>",8);
    assert(check("a.zone",many,4000007)==NX_CONTENT_E_COUNT);
    free(many);
}

static void filter_error(const char *s,size_t n,nx_content_err reason)
{
    nx_content_script out={0};
    log_state log={0};
    nx_content_err e=nx_content_filter(s,n,"demo",&out,log_drop,&log);
    assert(e==reason && !out.data && !out.len && !log.count);
}

static void drop_reason(const char *s,nx_content_err reason)
{
    log_state log={0};
    nx_content_script out={0};
    nx_content_err e=nx_content_filter(s,strlen(s),"demo",&out,log_drop,&log);
    if(e!=NX_CONTENT_OK) fprintf(stderr,"filter: %s\n",nx_content_strerror(e));
    assert(e==NX_CONTENT_OK);
    assert(log.count==1 && log.last==1 && log.reason==reason && out.len==0);
    nx_content_script_free(&out);
}

static void script_regressions(void)
{
    const char *const listed[]={
        "SETMSKIN","SETANIM","SETMUZZLEID","SETMUZZLE2ID","SETMUZZLE3ID",
        "SETRIBID","SETGUNID","SETGUN2ID","SETBODYFRAME","IMAGE","CHUT","APP",
        "ADDTILE","RENTILE","TSCROLL","SETMANENTRY","ADDMANSTR"
    };
    char in[64],want[64];
    for(size_t i=0;i<sizeof listed/sizeof listed[0];++i) {
        size_t n=strlen(listed[i]);
        for(size_t k=0;k<n;++k) in[k]=(char)(listed[i][k]>='A' && listed[i][k]<='Z'?listed[i][k]+32:listed[i][k]);
        strcpy(in+n,"  1\t\"x y\" other__z\n");
        strcat(strcpy(want,listed[i])," 1 \"x y\" other__z\n");
        script_case(in,want,0);
        script_case(listed[i],strcat(strcpy(want,listed[i]),"\n"),0);
    }
    script_case("SETANIM 1 2 3\nADDTILE 4 5\nIMAGE foo.png\n","SETANIM 1 2 3\nADDTILE 4 5\nIMAGE foo.png\n",0);
    script_case("func mover\nSETANIM 1\n\nendfunc\n","func mover\nSETANIM 1\n\nendfunc\n",0);
    script_case("func mover\nADDMAP ending\n\nendfunc\n","func mover\nADDMAP ending\n\nendfunc\n",0);
    script_case("func m\nquit\nADDMAP other__x\nendfunc\n","func m\nendfunc\n",2);
    script_case("ADDCUSTOMEP \"Ember Station: Act 1\" \"demo__ember_a\"\nADDMAP demo__ember_a\nADDMAP ending\n",
        "ADDCUSTOMEP \"Ember Station: Act 1\" \"demo__ember_a\"\nADDMAP demo__ember_a\nADDMAP ending\n",0);
    script_case("ADDCUSTOMEP \"Rock & Roll #2\" \"demo__room\"\n",
        "ADDCUSTOMEP \"Rock & Roll #2\" \"demo__room\"\n",0);
    script_case("# \"ADDMAP\nADDMAP ending;IMAGE x;QUIT;ADDMAP ending\n","\nADDMAP ending\nIMAGE x\nADDMAP ending\n",1);
    script_case("ADDCUSTOMEP \"012345678901234567890123456789012345678901234567\" \"demo__room\"\n",
        "ADDCUSTOMEP \"012345678901234567890123456789012345678901234567\" \"demo__room\"\n",0);
    script_case_mod("demo_","ADDMAP demo___room\nSETMAPBGM demo___room \"demo___track\"\n"
        "SETMAPSKY demo___room \"demo___sky\" plane\n",
        "ADDMAP demo___room\nSETMAPBGM demo___room \"demo___track\"\n"
        "SETMAPSKY demo___room \"demo___sky\" plane\n",0);
    script_case_mod("demo","SETMAPBGM demo__room \"demo___track\"\nSETMAPBGM demo__room \"demo_x__y\"\n","",2);
    script_case("ADDMAP ending\r\r\nADDMAP ending\r","ADDMAP ending\nADDMAP ending\n",0);
    script_case("ADDMAP ending\rADDMAP ending\n","",1);
}

static void script_rejections(void)
{
    char *buf=malloc(1048577);
    assert(buf);
    expect("a.script","func test\n",NX_CONTENT_E_FUNC);
    expect("a.script","endfunc\n",NX_CONTENT_E_FUNC);
    expect("a.script","func x\nFUNC y\nendfunc\nendfunc\n",NX_CONTENT_E_FUNC);
    expect("a.script","ADDMAP \"ending",NX_CONTENT_E_QUOTE);
    expect("a.script","func a\\b\nendfunc\n",NX_CONTENT_E_FUNC);
    expect("a.script","func x\nendfunc a\"b\"\n",NX_CONTENT_E_FUNC);
    expect("a.script","\xef\xbb\xbfrem x\n",NX_CONTENT_E_BYTE);
    expect("a.script","rem \x7f",NX_CONTENT_E_BYTE);
    filter_error("rem x\0y",7,NX_CONTENT_E_NUL);
    memset(buf,' ',513);
    script_case(" \t\r\n\n","\n\n",0);
    assert(check("a.script",buf,512)==NX_CONTENT_OK);
    filter_error(buf,513,NX_CONTENT_E_LINE);
    memset(buf,'\n',20001);
    assert(check("a.script",buf,20000)==NX_CONTENT_OK);
    filter_error(buf,20001,NX_CONTENT_E_LINES);
    for(size_t i=0;i<1048576;++i) buf[i]=(i%512==511)?'\n':' ';
    assert(check("a.script",buf,1048576)==NX_CONTENT_OK);
    filter_error(buf,1048577,NX_CONTENT_E_SIZE);
    free(buf);
    script_case("addmap ending\n","ADDMAP ending\n",0);
    script_case("\tADDMAP   ending\r\n","ADDMAP ending\n",0);
    script_case("ADDMAP demo__room\nADDMAP other__room\nADDMAP ending\n", "ADDMAP demo__room\nADDMAP ending\n",1);
    script_case("ADDCUSTOMEP \"A Room\" \"demo__room\"\nSETMAPSUN demo__room 1.0 2.0 -3.0 4.0\n",
        "ADDCUSTOMEP \"A Room\" \"demo__room\"\nSETMAPSUN demo__room 1.0 2.0 -3.0 4.0\n",0);
    script_case("SETMAPBGM demo__room \"demo__music\"\nSETMAPSKY demo__room \"clouds\" plane\n",
        "SETMAPBGM demo__room \"demo__music\"\nSETMAPSKY demo__room \"clouds\" plane\n",0);
    script_case("ADDMAP demo__room ADDMAP ending\nADDMAP ending\n","ADDMAP ending\n",1);
    script_case("SETMAPBGM demo__room \"../track\"\nADDMAP ending\n","ADDMAP ending\n",1);
    script_case("ADDMAP \"demo__room\"junk\nADDMAP ending\n","ADDMAP ending\n",1);
    script_case("func test\nADDMAP ending\nendfunc\nADDMAP ending\n",
        "func test\nADDMAP ending\nendfunc\nADDMAP ending\n",0);
    script_case("rem plain comment\nADDMAP ending","rem\nADDMAP ending\n",0);
    drop_reason("unlisted arg",NX_CONTENT_E_COMMAND);
    expect("a.script","ADDCUSTOMEP \"A;B\" \"demo__room\"",NX_CONTENT_E_QUOTE);
    expect("maps/map_a/mover.script","func \"other\"\nendfunc\n",NX_CONTENT_E_FUNC);
    drop_reason("ADDMAP demo__../path",NX_CONTENT_E_MAP);
    drop_reason("ADDMAP demo__ending",NX_CONTENT_E_MAP);
    drop_reason("ADDMAP demo__CON",NX_CONTENT_E_MAP);
    drop_reason("ADDMAP other__room",NX_CONTENT_E_MAP);
    drop_reason("ADDMAP",NX_CONTENT_E_ARGUMENTS);
    drop_reason("ADDMAP ending extra",NX_CONTENT_E_ARGUMENTS);
    drop_reason("ADDCUSTOMEP \"A\tB\" \"demo__room\"",NX_CONTENT_E_ARGUMENTS);
    drop_reason("ADDCUSTOMEP \"0123456789012345678901234567890123456789012345678\" \"demo__room\"",
        NX_CONTENT_E_ARGUMENTS);
    drop_reason("ADDCUSTOMEP \"A\\B\" \"demo__room\"",NX_CONTENT_E_ARGUMENTS);
    drop_reason("ADDCUSTOMEP \"A\"\"B\" \"demo__room\"",NX_CONTENT_E_ARGUMENTS);
    drop_reason("SETMAPBGM demo__room \"con\"",NX_CONTENT_E_ARGUMENTS);
    drop_reason("SETMAPBGM demo__room \"a:stream\"",NX_CONTENT_E_ARGUMENTS);
    drop_reason("SETMAPSKY demo__room \"cloud\" extra",NX_CONTENT_E_ARGUMENTS);
    drop_reason("SETMAPSUN demo__room NaN 0 0 0",NX_CONTENT_E_ARGUMENTS);
    drop_reason("SETMAPSUN demo__room 999999999999999999999999999999999999999999 0 0 0",NX_CONTENT_E_ARGUMENTS);
    drop_reason("IMAGE \"a\rb\"",NX_CONTENT_E_ARGUMENTS);
    drop_reason("SETANIM 1 2 3 4 5 6 7 8",NX_CONTENT_E_ARGUMENTS);
    fail_alloc=1;
    filter_error("ADDMAP ending",13,NX_CONTENT_E_NOMEM);
    fail_alloc=0;
}

int main(void)
{
    sample s[] = {
        {.path="data/a.PNG"}, {.path="a.ogg"}, {.path="a.wav"}, {.path="a.mdv4"}, {.path="a.pbin"},
        {.path="a.surf"}, {.path="a.zone"}, {.path="a.xfnt"}, {.path="a.xms"},
        {.path="a.txt"}, {.path="a.gd"}, {.path="a.luau"}, {.path="a.script"},
        {.path="a.mdx4"}, {.path="a.xskb"}, {.path="a.xska"}
    };
    unsigned char *large=calloc((size_t)134217729,1);
    assert(large);
    assert(check("a.mdx4",large,134217728)==NX_CONTENT_E_FRAME);
    assert(check("a.mdx4",large,134217729)==NX_CONTENT_E_SIZE);
    assert(check("a.gd",large,262145)==NX_CONTENT_E_SIZE);
    free(large);
    init_samples(s);
    for(size_t i=0;i<sizeof s/sizeof s[0];++i) sample_trials(&s[i]);
    assert(check("../a.png",NULL,0)==NX_CONTENT_E_PATH);
    nx_content_time_left(0);
    assert(check("a.png",s[0].bytes,s[0].len)==NX_CONTENT_E_LATE && check("a.ogg",s[1].bytes,s[1].len)==NX_CONTENT_E_LATE
        && check("a.surf",s[5].bytes,s[5].len)==NX_CONTENT_E_LATE && check("a.zone",s[6].bytes,s[6].len)==NX_CONTENT_E_LATE);
    nx_content_time_left(UINT64_MAX);
    assert(!check("a.png",s[0].bytes,s[0].len) && !check("a.ogg",s[1].bytes,s[1].len));
    assert(check("archive.dat",NULL,0)==NX_CONTENT_E_PATH);
    assert(check("a.txt",NULL,1)==NX_CONTENT_E_ARG);
    assert(nx_content_check("a.script",8,NULL,0,"demo",NULL,NULL,NULL)==NX_CONTENT_E_ARG);
    assert(check("a.txt","\xc0\x80",2)==NX_CONTENT_E_UTF8);
    assert(check("a.txt","\xed\xa0\x80",3)==NX_CONTENT_E_UTF8);
    assert(check("a.txt","\xf4\x90\x80\x80",4)==NX_CONTENT_E_UTF8);
    assert(check("a.txt","\xe0\x80\x80",3)==NX_CONTENT_E_UTF8);
    assert(check("a.txt","\xf0\x9f\x8c",3)==NX_CONTENT_E_UTF8);
    assert(check("a.txt","\xf0\x9f\x8c\x8d",4)==NX_CONTENT_OK);
    assert(check("a.txt","x\0y",3)==NX_CONTENT_E_NUL);
    binary_rejections(s);
    mover_script(&s[3]);
    zone_belts(&s[3]);
    xml_rejections();
    script_rejections();
    script_regressions();
    puts("content: 16 extension cohorts, 320000 seeded mutations passed");
    return 0;
}
