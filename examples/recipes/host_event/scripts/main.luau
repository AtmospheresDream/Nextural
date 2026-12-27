local seconds = 30
local gifts = {
    { kind = "food_soda", name = "Soda" },
    { kind = "armor_high", name = "Armour" },
    { kind = "gun_shotgun", name = "Shotgun" },
}
local nextGift = 0
local gift = nil

net.define("gift", { choice = "u8" }, { reliable = true })
net.on("gift", function(from, message)
    if from == 1 then gift = gifts[message.choice] end
end)

on("map_start", function()
    nextGift = game.time() + seconds
    gift = nil
end)

on("tick", function()
    if net.state() ~= "joined" and game.time() >= nextGift then
        nextGift = game.time() + seconds
        local choice = math.random(#gifts)
        gift = gifts[choice]
        if net.is_host() then net.send("all", "gift", { choice = choice }) end
    end
    if not gift then return end
    local visitor = player.get()
    if visitor and visitor.alive then
        if player.give(gift.kind) then
            ui.message("Gift: " .. gift.name)
        end
        gift = nil
    end
end)
