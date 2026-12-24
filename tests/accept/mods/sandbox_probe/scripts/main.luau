log.info("os=" .. type(os) .. " io=" .. type(io) .. " debug=" .. type(debug) .. " load=" .. type(load) .. " loadstring=" .. type(loadstring))
local ok, reason = pcall(require, "binary")
log.info("bytecode accepted=" .. tostring(ok))
if not ok then
    log.info(tostring(reason))
end
local compiled, value = pcall(require, "compiled")
log.info("compiled accepted=" .. tostring(compiled))
if compiled then log.info("compiled result=" .. tostring(value)) end
