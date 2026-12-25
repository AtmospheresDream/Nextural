local kinds = {
    "beast_brute", "beast_minibrute", "beast_greenbrute", "beast_shotbrute", "beast_launchbrute",
    "beast_flamebrute", "beast_fembrute", "beast_femmach", "beast_femrocket", "beast_femhoming",
    "beast_femflame", "beast_feminvis", "beast_femshot", "beast_femlaunch", "beast_jumpbrute",
    "beast_jumpbruteinvis", "beast_jumpbrutemach", "beast_jumpbrutelaunch", "beast_jumpbruteshot",
    "beast_jumpbruteflame", "beast_sawbot", "beast_gunbot", "beast_flamebot", "beast_rocketbot",
    "beast_launchbot", "beast_plasmbot", "beast_orbbot", "beast_skull", "beast_wasp", "beast_waspnest",
    "beast_invader", "beast_dino", "beast_dinosmall", "beast_dinoblue", "beast_dinoshade", "beast_bloop",
    "beast_minibloop", "beast_rocketslug", "beast_rocketslug_small", "beast_floater", "beast_bigeye",
    "beast_smalleye", "beast_lizard", "beast_lizardred", "beast_insect", "beast_biginsect", "beast_monsthand",
    "beast_monsthandleft", "beast_creep", "beast_creepboss", "beast_splaser", "beast_hunter",
    "beast_frogboss", "beast_brainsucker", "beast_brainsuckinv", "beast_brainprime", "beast_brainsuckerboss",
    "beast_undead", "beast_unclimb", "beast_hollow", "beast_spiderbomb", "beast_spiderclimb",
    "beast_spiderfall", "beast_turret", "beast_ceilturret", "beast_fishy", "beast_jelly", "beast_deepmine",
    "beast_globule", "beast_bat", "beast_waspbrute", "beast_largebloop", "beast_zombiecow",
}
local steps, made, old = 0, 0, {}

on("map_start", function()
    steps, made, old = 0, 0, {}
end)

on("tick", function()
    if not net.is_host() then
        return
    end
    steps += 1
    if made < #kinds and steps > 600 and steps % 60 == 0 then
        local turn = made * 2.4
        made += 1
        local ent = world.spawn(kinds[made], vector.create(math.sin(turn) * 1000, 60, math.cos(turn) * 1000))
        if ent then
            table.insert(old, { ent = ent, at = steps + 360 })
        else
            log("no " .. kinds[made])
        end
    end
    if old[1] and steps >= old[1].at then
        local ent = table.remove(old, 1).ent
        if ent.alive then
            ent:set_hp(1)
        end
    end
end)
