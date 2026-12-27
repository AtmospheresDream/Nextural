#define LANE 140.0f

static int lane(vec from, vec along, vec aside, float by)
{
    vec at = {from.x + aside.x * by, from.y, from.z + aside.z * by};
    vec end = {at.x + along.x * LANE, at.y, at.z + along.z * LANE};
    vec under[2] = {{at.x, at.y - 120, at.z}, {end.x, end.y - 120, end.z}};
    return sight_of(from, at) & sight_of(at, end) & 1 && !(sight_of(at, under[0]) & 1) && !(sight_of(end, under[1]) & 1);
}

static int way_round(vec along, vec around[2])
{
    static const float by[] = {80, 130, 180};
    vec chest = {run.at.x, run.at.y + 60, run.at.z}, ahead = {chest.x + along.x * 100, chest.y, chest.z + along.z * 100};
    if (sight_of(chest, ahead) & 1)
        return 0;
    for (int i = 0; i < (int)NX_COUNT(by); ++i)
        for (float side = 1; side >= -1; side -= 2) {
            vec aside = {-along.z * side, 0, along.x * side};
            if (!lane(chest, along, aside, by[i] - 35) || !lane(chest, along, aside, by[i] + 35))
                continue;
            vec first = {run.at.x + aside.x * by[i], run.at.y, run.at.z + aside.z * by[i]};
            around[0] = first;
            around[1] = (vec){first.x + along.x * LANE, first.y, first.z + along.z * LANE};
            return 1;
        }
    return 0;
}
