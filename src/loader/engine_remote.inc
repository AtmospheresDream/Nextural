static uint32_t remote_methods[1 + 0x180 / 4];
static uint32_t remote_used, remote_blast;

static int remote_copy(uint32_t ptr)
{
    uint32_t table;
    return remote_methods[1] && read_field(ptr, TYPE, &table, 4) && table == (uint32_t)(uintptr_t)(remote_methods + 1);
}

static int remote_centre(uint32_t ptr, float pos[3])
{
    return nx_main_thread() && remote_copy(ptr) && read_field(ptr, POS, pos, 12) &&
           fabsf(pos[0]) < 1e6f && fabsf(pos[1]) < 1e6f && fabsf(pos[2]) < 1e6f;
}

static uint32_t ENGINE_THISCALL remote_use(uint32_t ptr, uint32_t who)
{
    float pos[3];
    uint8_t dead;
    int active = remote_centre(ptr, pos) && read_field(ptr, DEAD, &dead, 1) && !dead;
    uint32_t result = engine_method(remote_used, ptr, (const uint32_t[3]){who});
    if (active && remote_copy(ptr) && read_field(ptr, DEAD, &dead, 1) && dead)
        coop_charge_result(ptr, CHARGE_RETURN, pos);
    return result;
}

static uint32_t ENGINE_THISCALL remote_killed(uint32_t ptr)
{
    float pos[3];
    uint16_t shot = remote_centre(ptr, pos) ? coop_charge_result(ptr, CHARGE_BLAST, pos) : 0;
    uint16_t old = shot ? coop_prop_source(shot) : 0;
    uint32_t result = ((kill_fn)(uintptr_t)remote_blast)(ptr);
    if (shot)
        coop_prop_source(old);
    return result;
}

static uint32_t remote_arm(uint32_t ptr, nx_game_ent *restore, float *velocity)
{
    if (build_id != 17658549 || !nx_main_thread() || !entry[DEAD] || !entry[POS] || !entry[VT_USE] ||
        !entry[VT_KILL] || !entry[VT_HURT] || !tracking_ready())
        return 0;
    uint32_t table = nx_addr_of("remote.table"), use = nx_addr_of("remote.use"), burst = nx_addr_of("remote.blast");
    uint32_t hurt = nx_addr_of("remote.hurt"), kill = nx_addr_of("remote.kill");
    if (!table || !use || !burst || !hurt || !kill || entry[VT_USE]->addr != 0x140 || entry[VT_KILL]->addr != 0x24 ||
        entry[VT_HURT]->addr != 0x18 || nx_addr_of("vt.burst") != 0x28 || nx_addr_of("vt.update") != 0xc ||
        !engine_executable(use) || !engine_executable(burst) || original_hurt(table) != hurt)
        return 0;
    if (restore) {
        live_ent *e = from_id(restore->index);
        if (!e)
            return 0;
        uint32_t speed = nx_addr_of("ent.speed");
        if (!velocity || !speed || !read_at(e->ptr, speed, velocity, 12) ||
            !isfinite(velocity[0]) || !isfinite(velocity[1]) || !isfinite(velocity[2]))
            return 0;
        *restore = e->handle;
        ptr = e->ptr;
        if (remote_copy(ptr))
            return ptr;
    }
    uint32_t *slot = field(ptr, TYPE, 4, 1);
    if (!slot || *slot != table)
        return 0;
    uint32_t copy[sizeof remote_methods / 4];
    if (!read_at(table - 4, 0, copy, sizeof copy) || !engine_executable(copy[4]) ||
        copy[1 + 0x24 / 4] != kill || copy[1 + 0x28 / 4] != burst || copy[1 + 0x140 / 4] != use)
        return 0;
    remote_used = use;
    remote_blast = burst;
    copy[1 + 0x140 / 4] = (uint32_t)(uintptr_t)remote_use;
    copy[1 + 0x28 / 4] = (uint32_t)(uintptr_t)remote_killed;
    memcpy(remote_methods, copy, sizeof copy);
    *slot = (uint32_t)(uintptr_t)(remote_methods + 1);
    return ptr;
}
