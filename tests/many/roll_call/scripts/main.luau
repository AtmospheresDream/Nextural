local sync = require("zt/sync")
net.define("count", { number = "u8" }, { reliable = true })

net.on("count", function(from, message)
    if net.is_host() and message.number == from then
        sync.var("seat" .. from, from)
        net.send(from, "count", { number = from })
    end
end)
