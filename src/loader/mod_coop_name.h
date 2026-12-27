#ifndef NX_MOD_COOP_NAME_H
#define NX_MOD_COOP_NAME_H

#include "nx_engine.h"
#include "../net/nx_net.h"
#include <stdio.h>

enum { COOP_NEWS_SIZE = 11, COOP_WORD_WIDTH = 260 };
typedef char coop_line_name[NX_NET_PEER_NAME_MAX + 3];

static inline const char *coop_sentence_name(coop_line_name out, const char *name, int size)
{
    int quote = 0;
    for (const char *p = name; *p; ++p)
        quote |= *p == '"' || (strchr(".!?:", *p) && (p[1] == ' ' || !p[1]));
    char *s = out + quote;
    snprintf(s, NX_NET_PEER_NAME_MAX + 1, "%s", name);
    if (!quote && !size)
        return out;
    int room = size ? 200 : COOP_WORD_WIDTH;
    if (!size)
        size = COOP_NEWS_SIZE;
    if (quote) {
        out[0] = '"';
        for (char *p = s; *p; ++p)
            if (*p == '"')
                *p = '\'';
        room -= (int)ceil(nx_text_width("\"\"", 2, size));
    }
    nx_text_cut(s, size, room);
    if (quote)
        strcat(s, "\"");
    return out;
}

#endif
