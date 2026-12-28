on("damage", function(ent, info)
    log.info(ent.kind, info.kind, info.amount)
end)

on("death", function(ent)
    log.info("death", ent.kind)
end)
