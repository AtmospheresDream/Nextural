export type Entity = {
    read kind: string,
    read pos: vector,
    read ori: vector,
    read vel: vector?,
    read awake: boolean?,
    read hp: number?,
    read hp_max: number?,
    read alive: boolean,
    read id: number,
    read peer: PeerId?,
    set_hp: (self: Entity, hp: number) -> boolean,
    set_pos: (self: Entity, pos: vector) -> boolean,
    hurt: (self: Entity, amount: number, source: Entity?) -> boolean,
    kill: (self: Entity, source: Entity?) -> boolean,
    push: (self: Entity, speed: vector) -> boolean,
}

export type DamageKind = "shot" | "head" | "kick" | "blast" | "lightning" | "fire" | "laser"
    | "melee" | "falling" | "crush" | "drowning" | "zone" | "script" | "other"
export type DamageInfo = { read amount: number, read source: Entity?, read kind: DamageKind }
export type ShotInfo = { read weapon: string, read mode: "primary" | "alt", read count: number }
export type ReloadInfo = { read weapon: string, read count: number, read loaded: number, read reserve: number }
export type RunInfo = {
    read map: string, read flag: number, read clean: boolean, read loaded: boolean,
    read console: boolean, read practice: boolean, read rules: boolean, read jumped: boolean,
    read session: boolean, read gap: boolean,
}
export type InputAction = "forward" | "back" | "left" | "right" | "jump" | "run" | "crouch" | "use"
    | "reload" | "kick" | "heal" | "fire" | "altfire" | "nightvision" | "flashlight"
export type StoreScalar = boolean | number | string
export type StoreValue = StoreScalar | { [string | number]: StoreScalar }
export type PeerId = number
export type PeerInfo = { id: PeerId, name: string, ping: number }
export type FieldType = "bool" | "u8" | "u16" | "u32" | "i32" | "f32" | "str" | "vec3"
export type MapInfo = { name: string, mod: string?, local_name: string?, campaign: string?, episode: string? }
export type MapEndReason = "exit" | "death" | "load" | "quit" | "other"

export type EventRegistration = ((event: "map_start", handler: (map: string, from_save: boolean) -> ()) -> ())
    & ((event: "map_end", handler: (map: string, reason: MapEndReason) -> ()) -> ())
    & ((event: "run_finish", handler: (steps: number, info: RunInfo) -> ()) -> ())
    & ((event: "tick", handler: (dt: number) -> ()) -> ())
    & ((event: "spawn", handler: (ent: Entity) -> ()) -> ())
    & ((event: "damage", handler: (ent: Entity, info: DamageInfo) -> ...(number | false | nil)) -> ())
    & ((event: "death", handler: (ent: Entity, killer: Entity?) -> ()) -> ())
    & ((event: "shot", handler: (player: Entity, info: ShotInfo) -> ()) -> ())
    & ((event: "reload", handler: (player: Entity, info: ReloadInfo) -> ()) -> ())
    & ((event: "weapon_change", handler: (player: Entity, weapon: string, previous: string) -> ()) -> ())
    & ((event: "pickup", handler: (player: Entity, item: Entity) -> ...(false | nil)) -> ())
    & ((event: "pickup_taken", handler: (player: Entity, kind: string, pos: vector) -> ()) -> ())
    & ((event: "zone_enter", handler: (zone: Entity, ent: Entity) -> ()) -> ())
    & ((event: "secret_found", handler: (count: number) -> ()) -> ())
    & ((event: "input", handler: (action: InputAction, down: boolean) -> ()) -> ())
    & ((event: "ui_draw", handler: () -> ()) -> ())
    & ((event: "save", handler: (slot: number) -> ()) -> ())
    & ((event: "load", handler: (slot: number) -> ()) -> ())
    & ((event: "net_session_start", handler: (is_host: boolean) -> ()) -> ())
    & ((event: "net_session_end", handler: (reason: string) -> ()) -> ())
    & ((event: "net_join", handler: (peer: PeerId, name: string) -> ()) -> ())
    & ((event: "net_leave", handler: (peer: PeerId, reason: string) -> ()) -> ())
declare on: EventRegistration

export type World = {
    map_name: () -> string,
    map_info: () -> MapInfo,
    find: (kind_or_prefix: string) -> { Entity },
    secrets: () -> (number?, number?),
    raycast: (from: vector, to: vector, ignore: Entity?) -> (boolean, vector?, Entity?),
    trigger: (tag: string) -> boolean,
    control: (target: Entity, action: string) -> boolean,
    pickup: (kind: string, pos: vector) -> Entity?,
    spawn: (kind: string, pos: vector, ori: vector?) -> Entity?,
    set_next_map: (name: string) -> boolean,
}
export type Player = {
    get: () -> Entity?,
    set_down: (on: boolean) -> boolean,
    view: () -> (vector?, vector?),
    give: (kind: string) -> boolean,
    inventory: (kind: string) -> number?,
    set_inventory: (kind: string, amount: number) -> boolean,
    take: (kind: string, amount: number) -> boolean,
}
export type Light = {
    set: ((name: string, percent: number) -> boolean)
        & ((name: string, percent: number, red: number, green: number, blue: number) -> boolean)
        & ((name: string, percent: number, red: number, green: number, blue: number, flicker: number) -> boolean),
}
export type Game = {
    skill: () -> (string, number),
    time: () -> number,
    steps: () -> number?,
    practice: () -> (),
    build: () -> number,
}
export type GhostStatus = "off" | "recording" | "saved" | "kept" | "full" | "invalid" | "error"
export type Ghost = {
    race: (limit: number, mode: ("last" | "best")?) -> number?,
    pose: (step: number?) -> (vector?, vector?),
    status: () -> GhostStatus?,
}
export type TextOptions = { size: number?, color: number?, align: ("left" | "center" | "right")? }
export type UI = {
    aspect: () -> number?,
    text: (x: number, y: number, s: string, opts: TextOptions?) -> (),
    rect: (x: number, y: number, w: number, h: number, color: number) -> (),
    image: (path: string, x: number, y: number, w: number, h: number) -> (),
    message: (s: string) -> (),
    project: (pos: vector) -> (number?, number?),
}
export type Store = {
    get: (key: string) -> StoreValue?,
    set: (key: string, value: StoreValue) -> (boolean, string?),
    del: (key: string) -> (),
}
export type Assets = { read_text: (path: string) -> (string?, string?) }
export type Log = { info: (...any) -> (), warn: (...any) -> () }

export type MessageSchema = { [string]: FieldType }
export type MessageData = { [string]: any }
export type MessageHandler = (from: PeerId, data: MessageData) -> ()
export type Net = {
    state: () -> ("none" | "hosting" | "joining" | "joined"),
    is_host: () -> boolean,
    self: () -> PeerId?,
    peers: () -> { PeerInfo },
    request_host: () -> (),
    define: (name: string, schema: MessageSchema, opts: { reliable: boolean? }?) -> (),
    send: (to: PeerId | "all" | "host", name: string, data: MessageData) -> boolean,
    on: (name: string, handler: MessageHandler) -> (),
    kick: (peer: PeerId) -> boolean,
}
export type Sync = {
    entity: (ent: Entity, opts: { fields: string?, rate: number? }?) -> number?,
    var: (name: string, value: StoreScalar?) -> StoreScalar?,
    on_var: (name: string, handler: (value: StoreScalar) -> ()) -> (),
    rpc: (name: string, schema: MessageSchema, handler: MessageHandler) -> (),
    call: (name: string, data: MessageData) -> boolean,
}

declare world: World
declare player: Player
declare light: Light
declare game: Game
declare ghost: Ghost
declare ui: UI
declare store: Store
declare assets: Assets
declare log: Log
declare net: Net
declare function print(...: any): ()
export type ModModules = {
    ["zt/world"]: World,
    ["zt/player"]: Player,
    ["zt/light"]: Light,
    ["zt/game"]: Game,
    ["zt/ghost"]: Ghost,
    ["zt/ui"]: UI,
    ["zt/store"]: Store,
    ["zt/assets"]: Assets,
    ["zt/log"]: Log,
    ["zt/net"]: Net,
    ["zt/sync"]: Sync,
}
declare function require<K>(name: K & (keyof<ModModules> | string)): index<ModModules & { [string]: any }, K>
