# Examples for the open list

Made by `rust/src/get/tests/open.rs` from throwaway keys (`NX_GET_WRITE=1 cargo test get::` in `rust/`). The rules are in [open-list.md](../../../../docs/spec/open-list.md). Every program that reads or writes an open list can check itself against them.

`about.txt` holds the public keys, the time `now` at which all of this counts, and the highest `serial` seen before.

| File | What comes out, with `owner.txt` at `now` |
|-|-|
| `owner.txt` | The owner's list: Nextural 1.1.0, Outposts by Atmosphere Studios, and the site key `site` for 85 more days |
| `open.txt` | Taken: Yard 1.0.1 by Rosa, The Pond 1.0.0 by Otto 2 |
| `statement.txt` | The text that Rosa's key has signed for Yard 1.0.1 |
| `open-update.txt`, `open-taken-over.txt` | Taken: Yard 1.0.2 with the key of Rosa, and with the key of Otto |
| `open-copies.txt` | Taken, but only Yard and The Pond are left. The other eleven look like something of the owner, or carry the name Nextural |
| `yard-1.0.1.zip`, `yard-1.0.2.zip` | The archives |
| `open-program.txt`, `lift.zip` | The list is taken. The archive is refused, because a library is in it |
| `refused/*.txt` | Each is refused whole. The name says why. The highest `serial` of `site` is the one in `about.txt` |

With another list of the owner:

| Owner's list | Open list | |
|-|-|-|
| `owner-withdrawn.txt`, `owner-over.txt` | `open.txt` | Refused, no site key counts |
| `owner-two-keys.txt` | `open-two-keys.txt`, `open.txt` | Taken |
| `owner-next-key.txt` | `open-next-key.txt` | Taken with `serial` 1, whatever was the highest one of `site` |
| `owner-next-key.txt` | `open.txt` | Refused |
