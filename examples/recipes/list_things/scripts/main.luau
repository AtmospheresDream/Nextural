on("map_start", function(map)
    local counts = {}
    local names = {}
    for _, thing in world.find("*") do
        local name = thing.kind
        if not counts[name] then
            table.insert(names, name)
            counts[name] = 0
        end
        counts[name] += 1
    end

    log.info(map)
    table.sort(names)
    for _, name in names do
        log.info(name, counts[name])
    end
end)
