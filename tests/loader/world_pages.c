#include <assert.h>
#include <stdint.h>
#include <string.h>

typedef unsigned GLenum;
typedef int GLint, GLsizei;
enum { GL_TRIANGLES = 4, GL_UNSIGNED_INT = 0x1405 };

static void page_data(GLenum, unsigned, const void *, GLenum);
static void page_sub(GLenum, unsigned, unsigned, const void *);
static void page_get(GLenum, GLint *);
static int page_error(void);
#include "world_pages.inc"

static unsigned ids[PAGE_INDICES + 2] = {0, 1, 2, 4, 5, 6, PAGE_VERTICES, PAGE_VERTICES + 1, PAGE_VERTICES + 2};
static unsigned char points[(PAGE_VERTICES + 3) * 32];
static const world_mesh map = {points, ids, sizeof points / 32, sizeof ids / 4, {0}, 7, 8};
static unsigned indices[PAGE_INDICES], full, writes, fail;
static unsigned char vertices[PAGE_VERTICES * 32];
static GLint array = 8;

static void page_get(GLenum id, GLint *value) { *value = id == PAGE_ARRAY_ID ? array : 7; }

static int page_error(void) { return fail != 0; }

static void page_data(GLenum target, unsigned size, const void *data, GLenum usage)
{
    assert(usage == PAGE_STATIC);
    if (data) {
        ++full;
        assert(target == PAGE_ARRAY ? data == points && size == sizeof points : data == ids && size == sizeof ids);
    } else {
        assert(size == (target == PAGE_ARRAY ? sizeof vertices : sizeof indices));
    }
}

static void page_sub(GLenum target, unsigned off, unsigned size, const void *data)
{
    ++writes;
    assert(off + size <= (target == PAGE_ARRAY ? sizeof vertices : sizeof indices));
    memcpy((target == PAGE_ARRAY ? vertices : (unsigned char *)indices) + off, data, size);
}

static void start(void)
{
    full = writes = 0;
    assert(pages_begin(&map, PAGE_ELEMENTS, sizeof ids, ids));
    assert(pages_begin(&map, PAGE_ARRAY, sizeof points, points));
    assert(pages.active == 2 && !full && !writes);
}

static void draw(unsigned first)
{
    uintptr_t at = (uintptr_t)pages_draw(&map, GL_TRIANGLES, 3, GL_UNSIGNED_INT, (void *)(uintptr_t)(first * 4)) / 4;
    assert(at + 3 <= pages.ni);
    for (unsigned i = 0; i < 3; ++i) {
        assert(indices[at + i] < pages.nv);
        assert(!memcmp(vertices + indices[at + i] * 32, points + ids[first + i] * 32, 32));
    }
}

int main(void)
{
    for (unsigned i = 0; i < map.nv; ++i)
        memcpy(points + i * 32, &i, sizeof i);
    start();
    array = 11;
    pages_draw(&map, GL_TRIANGLES, 3, GL_UNSIGNED_INT, NULL);
    assert(!writes);
    array = 8;
    draw(6);
    array = 11;
    const void *other = (const void *)(uintptr_t)12;
    assert(pages_draw(&map, GL_TRIANGLES, 3, GL_UNSIGNED_INT, other) == other);
    assert(pages.active == 2 && writes == 2);
    array = 8;
    draw(6);
    assert(writes == 2 && pages.nv == 3);
    draw(0);
    for (unsigned i = 0; i < 240; ++i) {
        pages_tick();
        draw(0);
    }
    assert(pages.nv == 3 && pages.ni == 3 && !full);
    draw(6);
    assert(writes == 8);
    pages_draw(&map, GL_TRIANGLES, PAGE_INDICES + 2, GL_UNSIGNED_INT, NULL);
    assert(!pages.active && full == 2);
    start();
    pages_draw(&map, GL_TRIANGLES, 9, GL_UNSIGNED_INT, NULL);
    assert(!pages.active && full == 2);
    start();
    fail = 1;
    pages_draw(&map, GL_TRIANGLES, 3, GL_UNSIGNED_INT, NULL);
    assert(!pages.active && full == 2);
    assert(!pages_begin(&map, PAGE_ELEMENTS, sizeof ids, ids));
    return 0;
}
