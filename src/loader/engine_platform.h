#ifndef NX_ENGINE_PLATFORM_H
#define NX_ENGINE_PLATFORM_H

#include "nx_loader.h"

#ifdef _WIN32
#include <windows.h>
#include <GL/gl.h>

#pragma GCC diagnostic ignored "-Wattributes"
#define ENGINE_THISCALL __thiscall

static SRWLOCK message_lock = SRWLOCK_INIT;

static void lock_messages(void) { AcquireSRWLockExclusive(&message_lock); }
static void unlock_messages(void) { ReleaseSRWLockExclusive(&message_lock); }

static void *engine_memory(uint32_t addr, uint32_t len, int write)
{
    void *ptr = (void *)(uintptr_t)addr;
    uint64_t p = addr, end = p + len;
    if (!write)
        return nx_mem_readable(ptr, len) ? ptr : NULL;
    if (!addr || !len || end > UINT32_MAX)
        return NULL;
    while (p < end) {
        MEMORY_BASIC_INFORMATION mi;
        if (!VirtualQuery((const void *)(uintptr_t)p, &mi, sizeof mi) || mi.State != MEM_COMMIT ||
            (mi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) ||
            !(mi.Protect & (PAGE_READWRITE | PAGE_WRITECOPY)))
            return NULL;
        p = (uint64_t)(uintptr_t)mi.BaseAddress + mi.RegionSize;
    }
    return ptr;
}

static int engine_executable(uint32_t addr)
{
    MEMORY_BASIC_INFORMATION mi;
    return addr && VirtualQuery((const void *)(uintptr_t)addr, &mi, sizeof mi) &&
           mi.State == MEM_COMMIT && !(mi.Protect & (PAGE_GUARD | PAGE_NOACCESS)) &&
           (mi.Protect & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE |
                          PAGE_EXECUTE_WRITECOPY));
}

static void engine_type_name(uint32_t addr, uint32_t ent, void *out)
{
    typedef void *(__thiscall *name_fn)(uint32_t, void *);
    ((name_fn)(uintptr_t)addr)(ent, out);
}

static uint32_t engine_method(uint32_t fn, uint32_t ent, const uint32_t args[3])
{
    uint32_t all[] = {ent, args[0], args[1], args[2]};
    return (uint32_t)nx_call_raw((nx_fn)(uintptr_t)fn, 1, all, 4);
}

uint32_t ENGINE_THISCALL nx_engine_used(uint32_t ptr, uint32_t who);

static int engine_patch_use(uint32_t slot)
{
    uint32_t fn = (uint32_t)(uintptr_t)nx_engine_used;
    DWORD old, ignored;
    if (!VirtualProtect((void *)(uintptr_t)slot, 4, PAGE_READWRITE, &old))
        return 0;
    memcpy((void *)(uintptr_t)slot, &fn, 4);
    VirtualProtect((void *)(uintptr_t)slot, 4, old, &ignored);
    return 1;
}

static void engine_skill_name(uint32_t addr, uint32_t id, void *out)
{
    __asm__ volatile ("call *%2" : "+a"(id), "+S"(out) : "r"(addr) : "ecx", "edx", "memory", "cc");
}

typedef void (APIENTRY *push_fn)(GLbitfield);
typedef void (APIENTRY *pop_fn)(void);
typedef void (APIENTRY *state_fn)(GLenum);
typedef void (APIENTRY *blend_fn)(GLenum, GLenum);
typedef void (APIENTRY *color_fn)(GLfloat, GLfloat, GLfloat, GLfloat);
typedef void (APIENTRY *move_fn)(GLfloat, GLfloat, GLfloat);

static pop_fn pop_attrib, pop_matrix;

static int engine_rect_begin(const float rgba[4], const float shift[2])
{
    HMODULE gl = GetModuleHandleW(L"opengl32.dll");
    static push_fn push;
    static state_fn enable, disable;
    static blend_fn blend;
    static color_fn color;
    static pop_fn push_matrix;
    static move_fn move;
    if (!gl)
        return 0;
    if (!push) {
        push = (push_fn)(nx_fn)GetProcAddress(gl, "glPushAttrib");
        pop_attrib = (pop_fn)(nx_fn)GetProcAddress(gl, "glPopAttrib");
        enable = (state_fn)(nx_fn)GetProcAddress(gl, "glEnable");
        disable = (state_fn)(nx_fn)GetProcAddress(gl, "glDisable");
        blend = (blend_fn)(nx_fn)GetProcAddress(gl, "glBlendFunc");
        color = (color_fn)(nx_fn)GetProcAddress(gl, "glColor4f");
        push_matrix = (pop_fn)(nx_fn)GetProcAddress(gl, "glPushMatrix");
        pop_matrix = (pop_fn)(nx_fn)GetProcAddress(gl, "glPopMatrix");
        move = (move_fn)(nx_fn)GetProcAddress(gl, "glTranslatef");
    }
    if (!push || !pop_attrib || !enable || !disable || !blend || !color || !push_matrix || !pop_matrix || !move)
        return 0;
    push(GL_ENABLE_BIT | GL_CURRENT_BIT | GL_COLOR_BUFFER_BIT);
    enable(GL_BLEND);
    blend(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    disable(GL_DEPTH_TEST);
    disable(GL_TEXTURE_2D);
    color(rgba[0], rgba[1], rgba[2], rgba[3]);
    push_matrix();
    move(shift[0], shift[1], 0);
    return 1;
}

static void engine_rect_end(void)
{
    pop_matrix();
    pop_attrib();
}

#else

#include <pthread.h>

#define ENGINE_THISCALL
static pthread_mutex_t message_lock = PTHREAD_MUTEX_INITIALIZER;

static void lock_messages(void) { pthread_mutex_lock(&message_lock); }
static void unlock_messages(void) { pthread_mutex_unlock(&message_lock); }

void *engine_memory(uint32_t addr, uint32_t len, int write);
int engine_executable(uint32_t addr);
void engine_type_name(uint32_t addr, uint32_t ent, void *out);
uint32_t engine_method(uint32_t fn, uint32_t ent, const uint32_t args[3]);
uint32_t nx_engine_used(uint32_t ptr, uint32_t who);
int engine_patch_use(uint32_t slot);
void engine_skill_name(uint32_t addr, uint32_t id, void *out);
int engine_rect_begin(const float rgba[4], const float shift[2]);
void engine_rect_end(void);

#endif
#endif
