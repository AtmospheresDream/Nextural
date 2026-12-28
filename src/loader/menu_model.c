#include "nx_menu.h"
#include <stdlib.h>
#include <string.h>

size_t nx_menu_order(size_t out[NX_MODS_DISCOVERY_MAX])
{
    unsigned char seen[NX_MODS_DISCOVERY_MAX] = {0};
    const nx_mod_set *set = nx_menu_set();
    size_t n = 0;
    for (size_t i = 0; i < nx.set.priority.count; ++i)
        for (size_t j = 0; j < set->count; ++j)
            if (!seen[j] && !strcmp(set->mods[j].folder, nx.set.priority.ids[i])) {
                seen[j] = 1;
                out[n++] = j;
            }
    for (size_t j = 0; j < set->count; ++j)
        if (!seen[j])
            out[n++] = j;
    return n;
}

int nx_menu_listed(const char *folder)
{
    for (size_t i = 0; i < nx.set.active.enabled_count; ++i)
        if (!strcmp(nx.set.active.enabled[i], folder))
            return 1;
    return 0;
}

int nx_menu_enabled(size_t record)
{
    const nx_mod_set *set = nx_menu_set();
    return record < set->count && nx_menu_listed(set->mods[record].folder);
}

int nx_menu_ready(const char *folder)
{
    char fetched[64];
    snprintf(fetched, sizeof fetched, "modsget/ready/%s/mod.txt", folder);
    return !nx_file_missing(fetched);
}

int nx_menu_missing(size_t listed)
{
    const nx_mod_set *set = nx_menu_set();
    const char *folder = nx.set.active.enabled[listed];
    char fetched[64];
    for (size_t i = 0; i < set->count; ++i)
        if (!strcmp(set->mods[i].folder, folder))
            return 0;
    snprintf(fetched, sizeof fetched, "mods/%s", folder);
    return nx_file_missing(fetched) && !nx_menu_ready(folder);
}

static int save(nx_mod_active a)
{
    if (!nx_active_save(&a)) {
        free(a.enabled);
        nx_notice("Could not write mods/active.txt. Check that the file and the mods folder are not read-only.");
        return 0;
    }
    free(nx.set.active.enabled);
    nx.set.active = a;
    return 1;
}

void nx_menu_forget(void)
{
    nx_mod_active a = nx.set.active;
    int damaged = nx.list_damaged;
    a.enabled = calloc(a.enabled_count + 1, sizeof *a.enabled);
    if (!a.enabled)
        return;
    a.enabled_count = 0;
    for (size_t i = 0; i < nx.set.active.enabled_count; ++i)
        if (!nx_menu_missing(i))
            strcpy(a.enabled[a.enabled_count++], nx.set.active.enabled[i]);
    if (save(a) && !damaged)
        nx_notice("The missing mods are switched off.");
}

int nx_menu_switch(const char *folder, int on)
{
    nx_mod_active a = nx.set.active;
    a.enabled = calloc(a.enabled_count + 1, sizeof *a.enabled);
    if (!a.enabled)
        return 0;
    a.enabled_count = 0;
    for (size_t i = 0; i < nx.set.active.enabled_count; ++i)
        if (strcmp(nx.set.active.enabled[i], folder))
            strcpy(a.enabled[a.enabled_count++], nx.set.active.enabled[i]);
    if (on)
        strcpy(a.enabled[a.enabled_count++], folder);
    if (!save(a))
        return 0;
    nx.restart = 1;
    if (nx_menu_set() != &nx.set)
        nx_menu_changed();
    return 1;
}

int nx_menu_toggle(size_t record)
{
    const nx_mod_set *set = nx_menu_set();
    return record < set->count && nx_menu_switch(set->mods[record].folder, !nx_menu_enabled(record));
}

int nx_menu_move(size_t record, int direction)
{
    const nx_mod_set *set = nx_menu_set();
    size_t order[NX_MODS_DISCOVERY_MAX], n = nx_menu_order(order), i = 0, j;
    nx_mod_order priority = {0};
    while (i < n && order[i] != record)
        ++i;
    if (i == n || (direction == -1 && !i) || (direction == 1 && i + 1 == n) ||
        (direction != 1 && direction != -1))
        return 0;
    j = direction == -1 ? i - 1 : i + 1;
    order[i] = order[j];
    order[j] = record;
    priority.ids = calloc(n, sizeof *priority.ids);
    if (!priority.ids)
        return 0;
    priority.count = n;
    for (i = 0; i < n; ++i)
        strcpy(priority.ids[i], set->mods[order[i]].folder);
    if (nx_mod_order_write(nx.directory, &priority)) {
        nx_mod_order_free(&priority);
        nx_notice("Could not write mods/loadorder.txt. Check that the file and the mods folder are not read-only.");
        return 0;
    }
    nx_mod_order_free(&nx.set.priority);
    nx.set.priority = priority;
    nx_match_moved();
    nx.restart = 1;
    if (nx_menu_set() != &nx.set)
        nx_menu_changed();
    return 1;
}
