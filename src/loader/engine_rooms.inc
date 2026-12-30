static int begin_rooms(void)
{
    if (!nx.ctx->in_level || !nx.map[0])
        return 0;
    HGLRC current = wglGetCurrentContext();
    unsigned char choice = nx_lighting();
    if (shine.generation == nx.map_generation && shine.choice == choice && shine.context == current)
        return 0;
    release_rooms();
    shine.generation = nx.map_generation;
    shine.choice = choice;
    shine.context = current;
    shine.fault = 0;
    return 1;
}
