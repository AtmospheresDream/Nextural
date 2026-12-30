#include "mods_int.h"
#include "nx_content.h"
#include "nx_gamedata.h"
#include "nx_luau.h"

#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#ifdef _WIN32
#include <windows.h>
#define SEPARATORS "/\\"
#else
#define SEPARATORS "/"
#endif

typedef struct {
    const char *path;
    int failed;
} diagnostics;

static void say(FILE *out, const char *fmt, ...)
{
    va_list args, again;
    va_start(args, fmt);
    va_copy(again, args);
    int n = vsnprintf(NULL, 0, fmt, args);
    char *line = n < 0 ? NULL : malloc((size_t)n + 1);
    if (line)
        vsnprintf(line, (size_t)n + 1, fmt, again);
    va_end(again);
    va_end(args);
    for (unsigned char *c = (unsigned char *)line; c && *c; ++c)
        if (*c == 0xC2 && c[1] >= 0x80 && c[1] < 0xA0)
            c[0] = c[1] = '?';
        else if (*c < 0x20 || *c == 0x7F)
            *c = '?';
    fprintf(out, "%s\n", line ? line : "out of memory");
    free(line);
}

static void report(diagnostics *diag, const char *file, const char *reason)
{
    say(stderr, "%s/%s: %s", diag->path, file, reason);
    diag->failed = 1;
}

static void manifest_issue(void *ctx, const char *line)
{
    diagnostics *diag = ctx;
    say(stderr, "%s", line);
    diag->failed = 1;
}

static void vfs_issue(void *ctx, int slot, const char *path, nx_vfs_err err)
{
    (void)slot;
    report(ctx, path, nx_vfs_strerror(err));
}

static void removed_command(void *ctx, uint64_t line, nx_content_err reason)
{
    diagnostics *file = ctx;
    say(stderr, "%s:%" PRIu64 ": %s", file->path, line, nx_content_strerror(reason));
    file->failed = 1;
}

static int check_content(const char *path, const unsigned char *data, size_t len, const char *id)
{
    nx_content_script filtered = {0};
    diagnostics file = {.path = path};
    nx_content_err err = nx_content_check(path, strlen(path), data, len, id, &filtered,
                                          removed_command, &file);
    nx_content_script_free(&filtered);
    if (err != NX_CONTENT_OK)
        say(stderr, "%s/%s: %s", id, path, nx_content_strerror(err));
    return err == NX_CONTENT_OK && !file.failed;
}

static void gd_issue(void *ctx, const char *id, size_t file, size_t line, const char *reason)
{
    diagnostics *diag = ctx;
    (void)id;
    (void)file;
    say(stderr, "%s:%zu: %s%s", diag->path, line, reason,
            strncmp(reason, "unknown", 7) || strchr(reason, '?') ? "" : ", the game has only those in docs/spec/gamedata.md");
    diag->failed = 1;
}

static int check_gamedata(const char *id, const char *path, const unsigned char *data, size_t len)
{
    size_t rows = nx_gd_v1_count();
    nx_gd_row *schema = calloc(rows, sizeof *schema);
    nx_gd_entry *plan = calloc(rows, sizeof *plan);
    nx_gd_binding binding;
    nx_gd_file file = {data, len};
    nx_gd_mod mod = {id, 0, &file, 1};
    diagnostics diag = {.path = path};
    if (schema && plan)
        for (size_t i = 0; i < rows; ++i)
            nx_gd_v1_key((uint32_t)i, &schema[i], &binding);
    int ok = schema && plan && nx_gd_resolve(schema, rows, &mod, 1, NULL, NULL, gd_issue, &diag, NULL, plan) &&
             !diag.failed;
    free(plan);
    free(schema);
    return ok;
}

static int check_pair(nx_vfs_root *root, const nx_vfs_index *index, const char *path,
                      unsigned char *data, size_t len, const char *id)
{
    char beside[NX_VFS_PATH_MAX + 16];
    unsigned char *meshes = NULL;
    size_t meshes_len = 0;
    nx_content_script out = {0};
    diagnostics file = {.path = path};
    nx_content_err err;
    snprintf(beside, sizeof beside, "%.*s/moverData.mdv4", (int)(strrchr(path, '/') - path), path);
    for (size_t i = 0; i < nx_vfs_index_count(index); ++i) {
        const nx_vfs_entry *entry = nx_vfs_index_at(index, i);
        if (!strcasecmp(entry->src, beside) &&
            nx_vfs_read(root, entry->src, entry->size, &meshes, &meshes_len))
            return 0;
    }
    if (!strcasecmp(strrchr(path, '/'), "/map.zone"))
        err = nx_content_zone(data, len, meshes, meshes_len, removed_command, &file);
    else
        err = nx_content_mover(data, len, meshes, meshes_len, id, &out, removed_command, &file);
    nx_content_script_free(&out);
    free(meshes);
    return err == NX_CONTENT_OK && !file.failed;
}

static int bones_fit(nx_vfs_root *root, const nx_vfs_index *index, const nx_vfs_entry *entry,
                     const unsigned char *data, size_t len)
{
    static const char ending[] = "_anim.xska";
    char beside[NX_VFS_PATH_MAX + 16];
    size_t n = strlen(entry->vpath), end = sizeof ending - 1;
    unsigned char *skeleton = NULL;
    size_t skeleton_len = 0;
    if (n <= end || strcmp(entry->vpath + n - end, ending))
        return 1;
    snprintf(beside, sizeof beside, "%.*s.xskb", (int)(n - end), entry->vpath);
    const nx_vfs_entry *bones = nx_vfs_resolve(index, beside, strlen(beside), -1);
    int fits = !bones || (!nx_vfs_read(root, bones->src, bones->size, &skeleton, &skeleton_len) &&
                          !nx_content_bones(skeleton, skeleton_len, data, len));
    free(skeleton);
    return fits;
}

static void check_index(nx_vfs_root *root, const nx_vfs_index *index,
                        const nx_mod_manifest *mod, diagnostics *diag)
{
    int main_found = !mod->script[0];
    uint64_t pictures = 0;
    const char *folder = "";
    int gd_found[NX_MODS_GAMEDATA_MAX] = {0};
    for (size_t i = 0; i < nx_vfs_index_count(index); ++i) {
        const nx_vfs_entry *entry = nx_vfs_index_at(index, i);
        const char *path = entry->src;
        const char *ext = strrchr(path, '.');
        if (nx_reflections_too_large(entry->vpath, entry->size)) {
            report(diag, path, "room pictures too large");
            continue;
        }
        unsigned char *data = NULL;
        size_t len = 0;
        nx_vfs_err err = nx_vfs_read(root, path, entry->size, &data, &len);
        if (err) {
            report(diag, path, nx_vfs_strerror(err));
            continue;
        }
        if (!check_content(path, data, len, mod->id))
            diag->failed = 1;
        if (ext && !strcasecmp(ext, ".gd") &&
            !check_gamedata(mod->id, path, data, len))
            report(diag, path, "gameplay data has problems");
        const char *name = strrchr(path, '/');
        if (mod->format == 1 && name && (!strcasecmp(name, "/map.mdx4") || !strcasecmp(name, "/map.zone")) &&
            nx_content_needs_two(!strcasecmp(name, "/map.zone"), data, len))
            report(diag, path, "this map needs Nextural 1.1.0-beta.11 or newer. Set format = 2 in mod.txt");
        if (name && (!strcasecmp(name, "/mover.script") || !strcasecmp(name, "/map.zone")) &&
            !check_pair(root, index, path, data, len, mod->id))
            report(diag, path, "the loader leaves lines out");
        size_t in = strlen(entry->vpath);
        while (in && entry->vpath[in - 1] != '/')
            --in;
        if (strncmp(entry->vpath, folder, in))
            pictures = 0;
        folder = entry->vpath;
        uint64_t before = pictures;
        if (!strncmp(folder, "custom/map_", 11))
            pictures += ext && !strcasecmp(ext, ".png") ? nx_content_picture(data, len) : 0;
        if (before <= NX_CONTENT_PICTURES_MAX && pictures > NX_CONTENT_PICTURES_MAX)
            report(diag, path, "the pictures of this map unpack to more than 1 GiB together");
        if (!entry->loader_only && !bones_fit(root, index, entry, data, len))
            report(diag, path, nx_content_strerror(NX_CONTENT_E_BONES));
        free(data);
        if (entry->loader_only) {
            if (!strcasecmp(path, mod->script))
                main_found = 1;
            for (size_t j = 0; j < mod->gamedata_count; ++j)
                if (!strcasecmp(path, mod->gamedata[j]))
                    gd_found[j] = 1;
        }
    }
    if (!main_found)
        report(diag, mod->script, "main script missing from loader index");
    for (size_t i = 0; i < mod->gamedata_count; ++i)
        if (!gd_found[i])
            report(diag, mod->gamedata[i], "gameplay data missing from loader index");
}

typedef struct {
    diagnostics *diag;
    const nx_vfs_index *index;
    char names[4096];
} map_files;

static int has_file(void *ctx, const char *path)
{
    const map_files *files = ctx;
    return nx_vfs_resolve(files->index, path, strlen(path), -1) ? 1 : strncmp(path, "data", 4) ? 0 : -1;
}

static void print_names(map_files *files)
{
    if (*files->names)
        say(stdout, "%s: not in the mod, so the game has to have these pictures, music and skies:%s",
            files->diag->path, files->names);
    files->names[0] = 0;
}

static void map_fault(void *ctx, nx_mod_map_state state, const char *text)
{
    map_files *files = ctx;
    size_t used = strlen(files->names), len = strlen(text);
    if (state == NX_MOD_MAP_FAULT)
        report(files->diag, "mod.txt", text);
    else if (state == NX_MOD_MAP_EMPTY)
        say(stdout, "%s: %s", files->diag->path, text);
    else {
        for (const char *at = files->names; (at = strstr(at, text)) != NULL; at += len)
            if (at[-1] == ' ' && (!at[len] || at[len] == ' '))
                return;
        if (used + len + 2 > sizeof files->names) {
            print_names(files);
            used = 0;
        }
        snprintf(files->names + used, sizeof files->names - used, " %s", text);
    }
}

static void check_map(nx_vfs_root *root, const nx_mod_map *map, const char *id, map_files *files)
{
    char path[NX_VFS_PATH_MAX + 1];
    unsigned char *surf = NULL;
    size_t len = 0;
    int n = snprintf(path, sizeof path, "custom/map_%s__%s/map.surf", id, map->id);
    const nx_vfs_entry *entry = nx_vfs_resolve(files->index, path, (size_t)n, -1);
    if (entry && nx_vfs_read(root, entry->src, entry->size, &surf, &len))
        len = 0;
    nx_mod_map_check(map, id, surf, len, has_file, map_fault, files);
    free(surf);
}

static int entrance(const nx_mod_manifest *mod, const char *map)
{
    for (size_t i = 0; i < mod->campaign_count; ++i)
        for (size_t j = 0; mod->campaigns[i].endless && j < mod->campaigns[i].episode_count; ++j)
            for (size_t k = 0; k < mod->episode_count; ++k)
                if (!strcmp(mod->episodes[k].id, mod->campaigns[i].episodes[j]) && !strcmp(mod->episodes[k].maps[0], map))
                    return 1;
    return 0;
}

static void check_files(nx_vfs_root *root, const nx_mod_manifest *mod, diagnostics *diag)
{
    nx_vfs_index *index = nx_vfs_index_new();
    nx_vfs_mapdir *dirs = calloc(mod->map_count + 1, sizeof *dirs);
    size_t count = 0;
    int slot;
    nx_vfs_err err = NX_VFS_E_NOMEM;
    if (dirs && index) {
        for (size_t i = 0; i < mod->map_count; ++i) {
            const nx_mod_map *map = &mod->maps[i];
            if (entrance(mod, map->id))
                continue;
            if (!nx_mod_directory(diag->path, map->dir))
                report(diag, map->dir, "missing or unsafe map directory");
            if (map->explicit_dir)
                dirs[count++] = (nx_vfs_mapdir){map->dir, map->id};
        }
        err = nx_vfs_index_add_mod(index, mod->id, dirs, count, &slot);
        if (!err)
            err = nx_vfs_index_scan(index, slot, root, vfs_issue, diag);
        if (!err) {
            nx_vfs_index_finish(index, vfs_issue, diag);
            check_index(root, index, mod, diag);
            map_files files = {diag, index, ""};
            for (size_t i = 0; i < mod->map_count; ++i)
                if (!entrance(mod, mod->maps[i].id))
                    check_map(root, &mod->maps[i], mod->id, &files);
            print_names(&files);
        }
    }
    if (err)
        report(diag, "mod.txt", nx_vfs_strerror(err));
    free(dirs);
    nx_vfs_index_free(index);
}

typedef struct {
    nx_vfs_root *root;
    const char *path;
    char rel[NX_VFS_PATH_MAX + 1];
    int depth, failed;
} sources;

static int compile_source(const sources *at)
{
    unsigned char *data = NULL;
    char *bytecode = NULL;
    size_t len = 0, bytecode_len = 0;
    int ok = 0;
    nx_vfs_err err = nx_vfs_read(at->root, at->rel, NX_VFS_SIZE_ANY, &data, &len);
    if (err || len > NX_LUAU_SOURCE_MAX) {
        say(stderr, "%s/%s: invalid source file", at->path, at->rel);
        free(data);
        return 0;
    }
    if (nx_luau_source_ok(data, len)) {
        bytecode = nx_luau_compile(data, len, &bytecode_len);
        ok = bytecode && bytecode_len && bytecode[0] != 0;
    }
    if (!ok) {
        int size = !bytecode || !bytecode_len ? 0 : bytecode_len < 4096 ? (int)bytecode_len - 1 : 4096;
        say(stderr, "%s/%s: Luau source or compile error%.*s", at->path, at->rel, size, size ? bytecode + 1 : "");
    }
    free(bytecode);
    free(data);
    return ok;
}

static void compile_folder(sources *at);

static int compile_entry(void *ctx, const char *name, int kind)
{
    sources *at = ctx;
    size_t end = strlen(at->rel), room = sizeof at->rel - end;
    const char *ext = strrchr(name, '.');
    int source = ext && (!strcasecmp(ext, ".luau") || !strcasecmp(ext, ".lua"));
    if (kind != 1 && !source)
        return 1;
    if ((size_t)snprintf(at->rel + end, room, "%s%s", end ? "/" : "", name) >= room) {
        say(stderr, "%s/%s: path too long", at->path, at->rel);
        at->failed = 1;
    } else if (kind == 1) {
        compile_folder(at);
    } else if (!compile_source(at)) {
        at->failed = 1;
    }
    at->rel[end] = 0;
    return 1;
}

static void compile_folder(sources *at)
{
    size_t size = strlen(at->path) + strlen(at->rel) + 2;
    char *folder = malloc(size);
    int listed = 0;
    if (folder && at->depth <= NX_VFS_DEPTH_MAX) {
        snprintf(folder, size, "%s%s%s", at->path, at->rel[0] ? "/" : "", at->rel);
        ++at->depth;
        listed = !nx_mod_list_folders(folder, compile_entry, at);
        --at->depth;
    }
    if (!listed) {
        say(stderr, "%s/%s: cannot inspect file tree", at->path, at->rel);
        at->failed = 1;
    }
    free(folder);
}

static const char *last_part(char *path)
{
    size_t end = strlen(path);
    while (end > 1 && strchr(SEPARATORS, path[end - 1]))
        path[--end] = 0;
    while (end && !strchr(SEPARATORS, path[end - 1]))
        --end;
    return path + end;
}

static int check_mod(char *path)
{
    nx_mod_manifest mod = {0};
    nx_vfs_root *root = NULL;
    nx_mod_issue issue = {0};
    diagnostics diag = {.path = path};
    unsigned char *data = NULL;
    size_t len = 0;
    const char *id = last_part(path);
    nx_vfs_err err = nx_vfs_root_open(path, &root);
    if (!err)
        err = nx_mod_small_read(path, root, "mod.txt", &data, &len);
    if (err)
        report(&diag, "mod.txt", nx_vfs_strerror(err));
    else if (check_content("mod.txt", data, len, id) &&
             !nx_mod_manifest_parse(&mod, id, data, len, &issue, manifest_issue, &diag))
        check_files(root, &mod, &diag);
    else
        diag.failed = 1;
    if (root) {
        sources at = {.root = root, .path = path};
        compile_folder(&at);
        diag.failed |= at.failed;
    }
    free(data);
    nx_mod_manifest_free(&mod);
    nx_vfs_root_close(root);
    say(stdout, "%s: %s", path, diag.failed ? "FAIL" : "PASS");
    return !diag.failed;
}

static int check_all(int argc, char **argv)
{
    int failed = 0;
    if (argc < 2) {
        say(stderr, "usage: nextural-check MOD_FOLDER...");
        return 2;
    }
    for (int i = 1; i < argc; ++i)
        if (!check_mod(argv[i]))
            failed = 1;
    return failed;
}

#ifdef _WIN32
int wmain(int argc, wchar_t **wide)
{
    char **argv = calloc((size_t)argc + 1, sizeof *argv);
    if (!argv)
        return 2;
    for (int i = 0; i < argc; ++i) {
        int size = WideCharToMultiByte(CP_UTF8, 0, wide[i], -1, NULL, 0, NULL, NULL);
        argv[i] = size > 0 ? malloc((size_t)size) : NULL;
        if (!argv[i] || !WideCharToMultiByte(CP_UTF8, 0, wide[i], -1, argv[i], size, NULL, NULL))
            return 2;
    }
    SetConsoleOutputCP(CP_UTF8);
    return check_all(argc, argv);
}
#else
int main(int argc, char **argv)
{
    return check_all(argc, argv);
}
#endif
