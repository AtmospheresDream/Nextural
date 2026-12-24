#ifndef NX_LOOKUP_H
#define NX_LOOKUP_H

#include "nx_luau.h"

#include <string>

extern "C" uint32_t nx_lookups_left;

inline void nx_lookup();

#define eq(a, b) (nx_lookup(), eq(a, b))
#include "Luau/DenseHash.h"
#undef eq

#include "Luau/Compiler.h"
#include "Luau/ParseResult.h"

struct nx_alike : Luau::ParseError, Luau::CompileError
{
    nx_alike()
        : Luau::ParseError(Luau::Location(), NX_LUAU_ALIKE)
        , Luau::CompileError(Luau::Location(), NX_LUAU_ALIKE)
    {
    }
};

inline void nx_lookup()
{
    if (!nx_lookups_left)
        throw nx_alike();
    --nx_lookups_left;
}

#endif
