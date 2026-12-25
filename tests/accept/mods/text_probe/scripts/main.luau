local PAGE = 240
local ROW, SIZE = 10, 0.08
local frames, page = 0, 0
local letters = {}
for code = 33, 126 do
    table.insert(letters, string.char(code))
end
local corners = {
    { 0, "left" }, { 0.5, "center" }, { 1, "right" }, { 1, "left" }, { 0, "right" }, { 0.02, "center" }, { 0.98, "center" },
}

local function letter_page()
    for i, letter in letters do
        ui.text(0.05 + (i - 1) % ROW * 0.09, 0.02 + (i - 1) // ROW * 0.095, letter, { size = SIZE })
    end
end

local function run_page(from)
    for i = from, math.min(from + 23, #letters) do
        local at = i - from
        ui.text(0.02 + at // 12 * 0.5, 0.02 + at % 12 * 0.08, letters[i]:rep(8), { size = 0.05 })
    end
end

local function corner_page()
    local long = ("W"):rep(24) .. ": 1023 health"
    for i, corner in corners do
        ui.text(corner[1], 0.12 * i, long, { size = 0.022, align = corner[2] })
    end
    ui.text(0.5, -0.05, "above the top", { align = "center" })
    ui.text(0.5, 1.05, "below the bottom", { align = "center" })
    ui.text(0.5, 1, "at the bottom", { align = "left" })
    ui.text(0, 0.9, ("WIDE "):rep(51), { size = 0.03 })
    ui.text(0.5, 0.94, ("WIDE "):rep(51), { size = 0.2, align = "center" })
end

local pages = {
    letter_page,
    function() run_page(1) end,
    function() run_page(25) end,
    function() run_page(49) end,
    function() run_page(73) end,
    corner_page,
}
local WEAPONS = { "gun_pistol", "gun_shotgun", "gun_subgun", "gun_launcher" }
local MESSAGES = {
    "The game shows this line for two seconds.",
    ("WIDE "):rep(25),
    "Not saved: the game cannot write to its save folder, and this line goes on for as long as a line of a mod may be, that is 128.",
}

on("ui_draw", function()
    if page > #pages then
        if frames % 60 == 0 then
            for i, line in MESSAGES do
                ui.message(line)
            end
        end
        frames += 1
        return
    end
    if frames % PAGE == 0 then
        page += 1
        log.info("page " .. page)
    end
    frames += 1
    if pages[page] then
        ui.rect(0, 0, 1, 1, 0x000000FF)
        pages[page]()
    end
end)

local given = 0
on("tick", function()
    if given < #WEAPONS and game.time() > given + 1 then
        given += 1
        player.give(WEAPONS[given])
    end
end)
