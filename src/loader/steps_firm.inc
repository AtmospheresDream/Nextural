#define AHEAD_FIRM 130.0f
#define STEP_UP 45.0f
#define STEP_DOWN 60.0f

static int firm(vec way)
{
    float long_by = flat(way) < 0.1f ? 0.1f : flat(way), floor = run.at.y;
    vec last = run.at;
    for (int i = 1; i <= 4; ++i) {
        vec here = {run.at.x + way.x / long_by * AHEAD_FIRM * (float)i / 4, 0, run.at.z + way.z / long_by * AHEAD_FIRM * (float)i / 4};
        float high = floor + STEP_UP, low = floor - STEP_DOWN;
        vec top = {here.x, high, here.z};
        if (!sight((vec){last.x, high, last.z}, top) || sight(top, (vec){here.x, low, here.z}))
            return 0;
        for (int k = 0; k < 4; ++k) {
            float middle = (low + high) / 2;
            if (sight(top, (vec){here.x, middle, here.z}))
                high = middle;
            else
                low = middle;
        }
        floor = high;
        last = here;
    }
    return 1;
}
