local current: string? = nil

on("map_start", function()
    current = world.map_info().local_name
end)

return function(name: string)
    return function(event: string, handler)
        on(event, function(...)
            if current == name then
                return handler(...)
            end
            return nil
        end)
    end
end
