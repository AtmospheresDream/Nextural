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
}
return (nil :: any) :: (name: string) -> Map
