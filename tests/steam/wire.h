#ifndef PRETEND_WIRE_H
#define PRETEND_WIRE_H

#include <stdint.h>

enum {
    PRETEND_MAGIC = 0x4d545350,
    PRETEND_HERE = 1,
    PRETEND_CALL,
    PRETEND_ANSWER,
    PRETEND_CLOSE,
    PRETEND_ALIVE,
    PRETEND_DATA,
    PRETEND_SURE,
    PRETEND_WRONG,
    PRETEND_KINDS,
    PRETEND_LONGEST = 1300,
    PRETEND_HEAD = 36
};

#pragma pack(push, 1)
typedef struct pretend_mail {
    uint32_t magic, kind;
    uint64_t from, to;
    uint32_t talk;
    int32_t channel;
    uint32_t size;
    uint8_t data[PRETEND_LONGEST];
} pretend_mail;
#pragma pack(pop)

#endif
