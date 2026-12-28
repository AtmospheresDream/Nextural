#include "nx_menu.h"
#include <string.h>
#include <windows.h>

nx_runtime nx;
static nx_mod_set preview, *shown;
static int changed;

nx_mod_set *nx_menu_set(void) { return shown; }
void nx_menu_changed(void) { ++changed; }
void nx_notice(const char *s) { snprintf(nx.notice, sizeof nx.notice, "%s", s); }
void nx_match_moved(void) {}
int nx_file_missing(const char *path) { return GetFileAttributesA(path) == INVALID_FILE_ATTRIBUTES; }
int nx_active_save(const nx_mod_active *a) { return nx_mod_active_write(nx.directory, a) == NX_MOD_OK; }

static int move(const char *dir, int writable, int scanned)
{
    size_t order[NX_MODS_DISCOVERY_MAX];
    shown = scanned ? &preview : &nx.set;
    changed = 0;
    nx.restart = 0;
    nx.notice[0] = 0;
    strcpy(nx.directory, dir);
    if (nx_mod_discover(shown, dir, 0, NULL, NULL) || shown->enabled_count != 2)
        return 0;
    int moved = nx_menu_move(0, 1);
    int ok = moved == writable && nx.restart == writable && nx_menu_order(order) == 2 &&
             order[0] == (size_t)writable && changed == (writable && scanned) &&
             (writable || strstr(nx.notice, "Could not write mods/loadorder.txt"));
    nx_mod_set_free(&nx.set);
    if (scanned)
        nx_mod_set_free(&preview);
    return ok;
}

static int check(int ok, const char *message)
{
    DWORD put;
    if (!ok) WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), message, (DWORD)strlen(message), &put, NULL);
    return ok;
}

BOOL WINAPI DllMain(HINSTANCE module, DWORD reason, LPVOID reserved)
{
    (void)module;
    (void)reserved;
    if (reason == DLL_PROCESS_ATTACH) {
        nx_mod_active active = {0};
        int ok = check(move("symbolic", 0, 0), "Move down should refuse a symbolic link\n");
        ok &= check(move("hard", 0, 1), "Move down should refuse a hard link\n");
        ok &= check(nx_mod_active_write("saved", &active) == NX_MOD_IO, "Saving should refuse a hard link\n");
        ok &= check(move("plain", 1, 0), "Move down should replace a regular file\n");
        ok &= check(move("missing", 1, 1), "Move down should create a missing file\n");
        ExitProcess(ok ? 0 : 1);
    }
    return TRUE;
}
