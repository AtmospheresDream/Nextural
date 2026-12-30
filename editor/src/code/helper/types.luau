export type What = "dies" | "taken" | "used" | "entered" | "near" | "moves" | "returns"
export type Thing = {
    name: string,
    at: vector,
    entity: Entity?,
    alive: boolean,
    moved: boolean,
    when: (self: Thing, what: What, run: () -> (), distance: number?) -> (),
    open: (self: Thing) -> boolean,
    start: (self: Thing) -> boolean,
}
export type Map = {
    thing: (name: string) -> Thing,
    on: EventRegistration,
    say: (words: string) -> (),
    rule: (event: {any}, test: {any}?, run: () -> (), ...any) -> (),
    take: (kind: string, amount: number) -> (),
    set_inventory: (kind: string, amount: number) -> (),
    control: (target: Thing, action: string) -> (),
    pickup: (kind: string, at: vector) -> (),
    trial: (run: () -> ()) -> (),
    trigger: (exit: string) -> boolean,
    wait: (seconds: number) -> number,
    message: (words: string) -> (),
    give: (kind: string) -> (),
    appear: (kind: string, count: number, at: vector) -> (),
    teleport: (at: vector) -> (),
    move: (target: Thing, at: vector) -> (),
    count: (counter: string, by: number) -> (),
}
return (nil :: any) :: (name: string) -> Map
