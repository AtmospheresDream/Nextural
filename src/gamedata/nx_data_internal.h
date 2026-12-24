#ifndef NX_DATA_INTERNAL_H
#define NX_DATA_INTERNAL_H
#include <stddef.h>
#include <stdint.h>
#include <float.h>
#include <string.h>
#include "nx_vfs.h"

static inline int nx_data_finite(double v) { return v>=-DBL_MAX && v<=DBL_MAX; }
static inline int nx_data_utf8(const void *bytes, size_t n)
{
    const unsigned char *s = bytes;
    size_t i=0;
    if (!s && n) return 0;
    while (i<n) {
        uint32_t c=s[i++], low; unsigned k;
        if (c<128) { if (!c) return 0; continue; }
        if (c>=194 && c<=223) { k=1; low=128; c&=31; }
        else if (c>=224 && c<=239) { k=2; low=2048; c&=15; }
        else if (c>=240 && c<=244) { k=3; low=65536; c&=7; }
        else return 0;
        if ((uint64_t)k>n-i) return 0;
        while(k--) {
            if ((s[i]&192)!=128) return 0;
            c=(c<<6)|(s[i++]&63u);
        }
        if(c<low || c>1114111u || (c>=55296 && c<=57343)) return 0;
    }
    return 1;
}
static inline int nx_data_mod_id(const char *s)
{
    char out[NX_VFS_PATH_MAX+1];
    return s && nx_vfs_valid_mod_id(s,strlen(s)) &&
        nx_vfs_path_normalize(s,strlen(s),0,out)==NX_VFS_OK;
}
static inline int nx_data_local(const char *s)
{
    char out[NX_VFS_PATH_MAX+1];
    return s && nx_vfs_valid_local_name(s,strlen(s)) &&
        nx_vfs_path_normalize(s,strlen(s),0,out)==NX_VFS_OK;
}
#endif
