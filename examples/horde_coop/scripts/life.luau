local life = {}
local scales = { [0]=0.5, [1]=0.8, [5]=1.3, [7]=1.3 }

function life.hit(s, hp: number, amount: number, skill: number)
    if s.down or s.pending or (s.safe or 0) > 0 then return false end
    local scale = scales[skill] or 1
    local hit = amount * scale
    if hp <= 0 or hit < hp then return nil end
    if hp <= 3 then
        s.down = true
        return false
    end
    s.pending = { hp=hp, hit=hit }
    return (hp - 1) / scale
end

function life.step(s, hp: number, dt: number)
    s.safe = math.max(0, (s.safe or 0) - dt)
    local p = s.pending
    s.pending = nil
    if p and hp < p.hp then
        local factor = if p.hp < 50 then 0.7 else 1
        if p.hp - hp < (p.hp - 1) * factor * 0.6 then factor *= 0.3 end
        s.down = p.hit * factor >= p.hp
    end
    return s.down
end

function life.up(s)
    s.down, s.pending, s.spot, s.safe = false, nil, nil, 2
end

function life.pin(spot: vector, pos: vector): vector?
    local dx, dz = spot.x - pos.x, spot.z - pos.z
    return if dx*dx + dz*dz > 1600 then vector.create(spot.x, pos.y, spot.z) else nil
end

return life
