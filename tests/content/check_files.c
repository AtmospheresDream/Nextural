#include "nx_content.h"
#include "nx_vfs.h"

#include <ftw.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

static const char *file;
static size_t root, checked, skipped, refused, removed;

static void removed_line(void *ctx, uint64_t line, nx_content_err reason)
{
    (void)ctx;
    ++removed;
    printf("%s:%" PRIu64 ": %s\n", file, line, nx_content_strerror(reason));
}

static unsigned char *load(const char *path, size_t *len)
{
    struct stat st;
    FILE *in = fopen(path, "rb");
    unsigned char *data = NULL;
    if (!in || fstat(fileno(in), &st) || !(data = malloc((size_t)st.st_size + 1)) ||
        fread(data, 1, (size_t)st.st_size, in) != (size_t)st.st_size) {
        perror(path);
        exit(2);
    }
    fclose(in);
    *len = (size_t)st.st_size;
    return data;
}

static nx_content_err check_pair(const char *path, int folder, const nx_content_script *script,
                                 unsigned char *zone, size_t zone_len)
{
    char mesh_path[4096];
    nx_content_script out = {0};
    size_t len;
    snprintf(mesh_path, sizeof mesh_path, "%.*smoverData.mdv4", folder, path);
    unsigned char *meshes = load(mesh_path, &len);
    nx_content_err err =
        script->data ? nx_content_mover(script->data, script->len, meshes, len, "demo", &out,
                                        removed_line, NULL)
                     : nx_content_zone(zone, zone_len, meshes, len, removed_line, NULL);
    nx_content_script_free(&out);
    free(meshes);
    return err;
}

static int visit(const char *path, const struct stat *st, int kind, struct FTW *where)
{
    char key[NX_VFS_PATH_MAX + 1];
    const char *rel = path + root + strspn(path + root, "/");
    nx_content_script script = {0};
    nx_content_err err;
    size_t len;
    (void)st;
    if (kind != FTW_F)
        return 0;
    if (nx_vfs_path_normalize(rel, strlen(rel), NX_VFS_FILE, key)) {
        ++skipped;
        return 0;
    }
    unsigned char *data = load(path, &len);
    file = rel;
    ++checked;
    err = nx_content_check(rel, strlen(rel), data, len, "demo", &script, removed_line, NULL);
    if (!err && (!strcmp(path + where->base, "mover.script") ||
                 !strcmp(path + where->base, "map.zone")))
        err = check_pair(path, where->base, &script, data, len);
    if (err) {
        ++refused;
        printf("%s: %s\n", rel, nx_content_strerror(err));
    }
    nx_content_script_free(&script);
    free(data);
    return 0;
}

int main(int argc, char **argv)
{
    for (int i = 1; i < argc; ++i) {
        root = strlen(argv[i]);
        if (nftw(argv[i], visit, 16, FTW_PHYS)) {
            perror(argv[i]);
            return 2;
        }
    }
    printf("%zu files checked, %zu refused, %zu script lines removed, %zu not loadable\n",
           checked, refused, removed, skipped);
    return refused || removed;
}
