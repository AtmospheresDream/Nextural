#include "nx_menu.h"
#include "../../src/mods/mods_int.h"
#include <io.h>
#include <stdio.h>
#include <string.h>
#include <windows.h>

nx_runtime nx;
static nx_ctx ctx;
static wchar_t dir[1024];
static int failures;

nx_save_context nx_save_current(void) { return (nx_save_context){"evil", "ember"}; }
void nx_read_lock(void) {}
void nx_read_unlock(void) {}

static void check(int ok, const char *what)
{
    if (!ok) {
        ++failures;
        printf("links: %s\n", what);
    }
}

static int holds(const char *path, const char *text)
{
    char got[64] = "";
    FILE *f = fopen(path, "rb");
    size_t n = f ? fread(got, 1, sizeof got - 1, f) : 0;
    if (f)
        fclose(f);
    return f && n == strlen(text) && !strcmp(got, text);
}

static void *open_real(const char *path, const char *mode, int share)
{
    return _fsopen(path, mode, share);
}

static void *open_nothing(const char *path, const char *mode, int share)
{
    (void)mode;
    (void)share;
    return !strcmp(path, "NUL") ? stdout : NULL;
}

static int save(const char *path)
{
    FILE *f = nx_save_open((nx_fn)open_real, path, "wb", 0x40);
    int disk = f && GetFileType((HANDLE)_get_osfhandle(_fileno(f))) == FILE_TYPE_DISK;
    return f && fputs("SAVE", f) >= 0 && !fclose(f) && disk;
}

int main(void)
{
    static const char *const linked[] = {
        "mods/evil/log.txt",     "mods/evil/chain.txt",       "mods/evil/dangling.txt",
        "mods/evil/UPPER.txt",   "mods/evil/inside.txt",      "mods/folder/save/store.dat",
        "mods/whole/victim.txt", "mods/nowhere/save/new.txt", "mods/bans.txt",
    };
    unsigned char *data;
    size_t len;
    FILE *f;
    GetCurrentDirectoryW(1000, dir);
    wcscat(dir, L"\\");
    ctx.game_dir = dir;
    ctx.tainted = 1;
    nx.ctx = &ctx;
    for (size_t i = 0; i < NX_COUNT(linked); ++i) {
        check(!nx_file_write(linked[i], "MARK", 4, 1), linked[i]);
        check(!nx_file_write(linked[i], "MARK", 4, 0), linked[i]);
        check(!nx_file_read(linked[i], 4096, &data, &len), linked[i]);
        nx_file_io.remove_file(NULL, linked[i]);
        check(nx_file_write("mods/evil/plain.tmp", "MARK", 4, 0), "temporary file");
        nx_file_io.replace_file(NULL, "mods/evil/plain.tmp", linked[i]);
        nx_file_io.remove_file(NULL, "mods/evil/plain.tmp");
        nx_file_io.replace_file(NULL, linked[i], "mods/evil/moved.txt");
    }
    save("save/slot1.sav");
    save("save/slot2.sav");
    check(nx_mod_write_bytes("mods", "conflicts.log", (const unsigned char *)"MARK", 4) != NX_MOD_OK,
          "a list in the mods folder that is a link");
    check(holds("../outside/victim.txt", "ORIGINAL"), "the file outside was changed");
    check(holds("save/slot1.sav", "ORIGINAL"), "the player's own save was changed");
    check(GetFileAttributesA("../outside/made.txt") == INVALID_FILE_ATTRIBUTES &&
              GetFileAttributesA("../outside/made") == INVALID_FILE_ATTRIBUTES,
          "a link to nothing made a file outside");
    check(nx_file_write("mods/evil/new/plain.txt", "one", 3, 1) &&
              nx_file_write("mods/evil/new/plain.txt", " two", 4, 1) &&
              holds("mods/evil/new/plain.txt", "one two") &&
              nx_file_read("mods/evil/new/PLAIN.txt", 4096, &data, &len) && len == 7,
          "an ordinary file");
    check(save("save/slot3.sav") && holds("modsaves/evil/ember/slot3.sav", "SAVE") &&
              nx_mod_write_bytes("mods", "schema.txt", (const unsigned char *)"x", 1) == NX_MOD_OK,
          "an ordinary save and list");
    check(nx_save_reachable("modsaves/evil/ember/slot3.sav") && !nx_save_reachable("modsaves/evil/ember/slot4.sav") &&
              (f = nx_save_open((nx_fn)open_real, "save/slot3.sav", "rb", 0x40)) != NULL && !fclose(f),
          "reading an ordinary save");
    check(SetCurrentDirectoryW(L"..") && !nx_save_reachable("modsaves/evil/ember/slot3.sav") &&
              !nx_save_open((nx_fn)open_real, "save/slot3.sav", "rb", 0x40) &&
              nx_save_open((nx_fn)open_nothing, "save/slot3.sav", "wb", 0x40) == stdout && SetCurrentDirectoryW(dir),
          "a save that the game cannot name");
    char settings[16];
    check(!nx_settings_text(settings, sizeof settings) && !*settings, "settings that are not there");
    f = fopen("settings.conf", "wb");
    check(f && fputs("SETK k_up 84\nSETK k_down 71\n", f) >= 0 && !fclose(f) &&
              nx_settings_text(settings, sizeof settings) == 15 && !strcmp(settings, "SETK k_up 84\nSE") &&
              !nx_file_read("settings.conf", 4096, &data, &len) && !nx_file_write("settings.conf", "x", 1, 1),
          "the player's settings");
    if (!failures)
        puts("links: nothing outside was read or changed");
    return failures != 0;
}
