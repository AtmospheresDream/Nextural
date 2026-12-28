#include "nx_state.h"
#include <string.h>

#define LIBRARY_SLOT_MAX 0x3ffu
#define SOUND_RECORD 32u
#define SOUND_BUFFER 28u

static int call_path(const char *id, uint32_t ecx, const char *path, uint32_t *ret)
{
    uint32_t args[8] = {ecx};
    uint64_t value = 0;
    if (nx_gstr_make(args + 1, path, (uint32_t)strlen(path)))
        return 0;
    if (ret ? nx_game_call(id, args + 1, 7, &value) != 0
            : !nx_call_special(id, "ecx=table,stack=str28,pop=0", args, 8, NULL)) {
        nx_gstr_free(args + 1);
        return 0;
    }
    if (ret)
        *ret = (uint32_t)value;
    return 1;
}

static int reload_sound(const char *path, const char *file)
{
    static int silent;
    static const char *const stop[] = {"sound.stop_main", "sound.stop_low", "sound.stop_high"};
    const unsigned char *records = (const unsigned char *)(uintptr_t)nx_addr_of("sound.records");
    char name[NX_VFS_PATH_MAX + 1];
    uint32_t slot = 0, buffer;
    snprintf(name, sizeof name, "%.*s", (int)(strlen(file) - 4), file);
    if (!records || !nx_hook_ok("sound.load_wav") || !call_path("sound.slot", 0, name, &slot) ||
        !slot || slot > LIBRARY_SLOT_MAX)
        return 0;
    memcpy(&buffer, records + slot * SOUND_RECORD + SOUND_BUFFER, sizeof buffer);
    if (!buffer)
        return 0;
    for (; silent < (int)NX_COUNT(stop); ++silent)
        if (nx_game_call(stop[silent], NULL, 0, NULL))
            return 0;
    if (!call_path("sound.load_wav", slot, path, NULL))
        return 0;
    memcpy(&buffer, records + slot * SOUND_RECORD + SOUND_BUFFER, sizeof buffer);
    return buffer != 0;
}

static int reload_font(const char *path, const char *file)
{
    static const char *const tables[][2] = {{"outx.xfnt", "font.outx"},
                                            {"outx.xfnt", "font.outx_second"},
                                            {"tfont.xfnt", "font.tfont"},
                                            {"lcdfont.xfnt", "font.lcdfont"}};
    int done = 0;
    for (size_t i = 0; i < NX_COUNT(tables); ++i) {
        uint32_t table = nx_addr_of(tables[i][1]);
        if (!strcmp(file, tables[i][0]) && table)
            done |= call_path("font.load", table, path, NULL);
    }
    return done;
}

void nx_early_refresh(void)
{
    const char *last = "";
    int unused = 0;
    if (!nx_main_thread() || !nx_hook_ok("fs.open_read") || !nx.admitted)
        return;
    for (size_t i = 0; i < nx_vfs_index_count(nx.index); ++i) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, i);
        const char *path = e->vpath, *file = strrchr(path, '/');
        size_t n = strlen(path);
        unsigned base;
        int sound, font;
        if (e->loader_only || !nx.admitted[i] || !file++ || !strcmp(path, last))
            continue;
        last = path;
        sound = !strncmp(path, "data3/sound", 11) && !strcmp(path + n - 4, ".wav") &&
                file == path + (strncmp(path + 11, "_glob", 5) ? 12 : 17);
        font = !strncmp(path, "data/font/", 10) && file == path + 10 && !strcmp(path + n - 5, ".xfnt");
        if (!sound && !font && !nx_early_kept(path))
            continue;
        base = nx_base_file(NULL, path);
        if (!(base & NX_MOD_BASE_FILE))
            continue;
        if (base & NX_MOD_BASE_KEPT)
            nx_log("%s: the game has already read its own copy and keeps it", path);
        else if (sound ? reload_sound(path, file) : font && reload_font(path, file))
            nx_log("%s: loaded again from the mod", path);
        else {
            nx.admitted[i] = NX_FILE_UNUSED;
            unused = 1;
            nx_log("%s: not loaded again, the game keeps its own copy", path);
        }
    }
    if (unused)
        nx_conflicts();
}
