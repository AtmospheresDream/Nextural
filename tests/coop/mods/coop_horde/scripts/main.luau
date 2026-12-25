local kinds = { "beast_brute", "beast_hollow", "beast_jumpbrute", "beast_brute" }
local steps, made = 0, 0

on("map_start", function()
    steps, made = 0, 0
end)

on("tick", function()
    steps += 1
    if made < 14 and steps > 900 and steps % 45 == 0 and net.is_host() then
        local turn = made * 2.4
        made += 1
        world.spawn(kinds[made % 4 + 1], vector.create(math.sin(turn) * 1000, 40, math.cos(turn) * 1000))
    end
end)
