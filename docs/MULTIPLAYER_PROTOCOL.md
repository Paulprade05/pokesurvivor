# Binary multiplayer frames, version 1

> **Estado:** vigente · **Contenido de:** 2026-11-21 · **Revisado:** 2026-12-10. Tramas binarias del cooperativo (sólo conexión directa).

Based on main `803125dfdf3066fe6cf65f490f1e7b577871a295`.
This change reduces application payload bytes, not message frequency. The
existing reliable, ordered WebRTC data channel and 15 Hz direct update rate
remain. Firebase signaling, start-message fallback, gameplay, pause reconciliation
and saving are unchanged. Neither TURN nor the disabled RTDB gameplay relay is
enabled. No additional service or package is required.

## Compatibility and delivery

Each new data channel starts in JSON mode and sends the JSON capability message
`{"k":"net-cap","binary":1}` on open, before any peer-open gameplay callbacks.
Only receipt of the matching capability enables binary sends to that peer.
Older clients ignore the unknown message kind and continue using JSON. Unknown
versions also retain JSON; reconnecting resets the capability. Since the channel
is ordered, the sender's capability precedes its binary frames at the receiver.

Only `k: "f"` frames are candidates. Each send compares the encoded frame against
its UTF-8 JSON byte count, and uses binary only if smaller. Unsupported values
and packets exceeding the codec limits retain the existing JSON path. Start and
other control messages remain JSON. Mixed peers can coexist in the same room.
No event is deliberately discarded or coalesced, and no delta baseline or
shared string dictionary can become desynchronized.

## Wire format

A packet starts with bytes `0x50 0x53 0x01` (PS, version 1), followed by one value.
Tags: 0 null, 1 false, 2 true, 3 unsigned safe integer, 4 negative magnitude,
5 little-endian float64, 6 positive hundredths, 7 negative hundredths,
8 UTF-8 string, 9 array, 10 object. Tags 32–127 embed integers 0–95;
128–223 embed -1 through -96. Other tags are reserved and rejected.

Integers and lengths use unsigned base-128 varints, bounded to JS safe integers.
Strings have a byte length; arrays/objects have an element/property count.
Object entries are UTF-8 keys followed by values. Hundredths are used only when
reconstruction is exactly equal to the source JS number. Other finite numbers
retain float64 precision, including very large enemy HP. The decoded value always
equals `JSON.parse(JSON.stringify(value))`: -0 is sent as 0, NaN/Infinity as null,
and undefined/functions become null inside arrays and are omitted from objects
(as JSON does), so they no longer force the whole frame back to JSON. Lone UTF-16
surrogates, other unsupported types (BigInt, Date, ...) and cycles still fall back
to JSON on send.

Decode limits: 1 MiB per binary packet, 100,000 values and depth 32. The decoder
rejects truncated/trailing data, unknown versions/tags, bad UTF-8, overlong or
unsafe integers, duplicate keys and impossible lengths. Object keys are defined
as own properties, including `__proto__`. Malformed packets and binary packets
received before negotiation are discarded, counted and never reach Coop.
These limits bound decoding; they do not add gameplay validation to the existing
JSON trust model.

## Reproducible measurement

Run `node tools/bench_net.cjs`. These are synthetic packets based on the actual
`coop.js` schema, not captures of real matches. Host examples include two player
states, 12 damage events, pause/level state and Arceus. Payload size per recipient:

| Example | JSON bytes | Selected bytes | Reduction |
| --- | ---: | ---: | ---: |
| Guest | 111 | 71 | 36.0% |
| Host, 0 enemies | 552 | 370 | 33.0% |
| Host, 30 enemies | 1,361 | 880 | 35.3% |
| Host, 100 enemies | 3,301 | 2,070 | 37.3% |
| Host, 300 enemies | 8,901 | 5,471 | 38.5% |
| Host, 600 enemies | 17,048 | 10,348 | 39.3% |

For the 100-enemy example at 15 Hz, application payload falls from 48.35 to
30.32 KiB/s per recipient. Three recipients multiply the corresponding host
traffic by three. This is not a billable TURN traffic estimate: protocol overhead,
retransmissions, relay usage and changing match states are not included.

The bandwidth saving costs CPU: the send path still builds JSON to guarantee
that binary never increases a frame's size, then also encodes binary. On this
Windows/Node 24 run, encode/select/decode took about 0.15 ms for 100 enemies and
0.56 ms for 600, versus about 0.04/0.22 ms for JSON encode/decode. These are local
microbenchmarks, not browser or mobile performance guarantees. Profile real
matches before claiming lower latency or equivalent battery consumption.

## Observability

`G.Net.stats` in a development build exposes cumulative `sentBytes`, `jsonBytes`
(the equivalent JSON size), `recvBytes`, `binarySent`, `binaryRecv` and
`invalidBinary`, alongside the existing message counters. Payload byte counters
exclude capability messages, signaling, RTDB, SCTP/DTLS/IP/TURN overhead and failed
sends. Values accumulate for the lifetime of the page: take before/after deltas
for a particular match. Savings = `1 - deltaSentBytes / deltaJsonBytes` when the
denominator is nonzero. The normal production build still hides `G`; no debug
endpoint or additional telemetry is introduced.

## Validation

`node --test tests/net.test.cjs` covers lossless frames and numeric extremes,
Unicode, malformed/truncated packets, prototype-safe keys, 500 deterministic
random cases, per-peer negotiation, JSON fallback, reconnects, successful-send
counters, the disabled relay, and frames generated by the real `Coop.tick` for
both host and guest with test world/network doubles.

`node tools/build.js`, `node tools/export_data.js`, and
`python tools/make_seo_pages.py` regenerate the normal protected distribution.
No desktop/browser-control tests were used. Real cross-browser WebRTC sessions,
mobile CPU, NAT traversal and TURN are not validated by these automated tests.
This bandwidth/cost implementation change does not add a player changelog entry.

# Signalling attempt numbers (2026-10-21)

Signalling still travels through `rooms/{room}/q/{to}` as `{f, sig}`. Each host
connection attempt now has a number `a` (a counter per host page, increasing).
The host puts it in its offer and ICE candidates; the guest copies it into its
answer and candidates. A receiver applies a description or candidate only to the
connection of the same attempt: older ones are dropped, and guest-side candidates
of a newer attempt wait until its offer is applied (the guest may be fetching
TURN credentials). A missing `a` (older clients) counts as the current attempt,
so mixed versions behave as before.

ICE candidates that arrive before the remote description (the offer on the
guest, the answer on the host) are queued and applied right after it. The host
used to drop the ones that arrived while it applied the answer.

Without `RTCPeerConnection` (WebRTC disabled or blocked) the pair is `failed`,
not `relay` (the database relay is off), and it is not retried. `G.Net.noRtc`
lets the room explain it.

During a co-op run `syncMembers(uids, true)` keeps peers whose direct channel is
open even if their seat vanished from the room (a short Realtime Database outage
runs the `onDisconnect`, both on the server and locally in the SDK), and the room
UI no longer closes the network when the room node disappears mid-run; it is
closed when the run ends. A guest whose seat was removed writes it again when no
run is active and the room is open (the rules allow it) and re-arms its
`onDisconnect`; a host's room removed that way is not recreated. Covered by
`tests/net.test.cjs` with WebRTC and Firebase test doubles.

Lobby readiness (#97) is a new peer-to-peer control message, guest to host:
`{k:'rdy', on:0|1}`, JSON over the data channel only (never the database). Older
clients ignore it; a guest that never sends it is not counted as "not ready".
The `start` message is accepted only from the room's host (`from === room.host
=== cfg.host`) by a member listed in `cfg.members`, also from the results screen.

# World version `wv` (2.0, 2026-10-31)

The world tile grows from 32 to 48 units (`G.World.TS`), so terrain, broken props
(`pb [tx,ty]`) and arena configs (`{tx,ty,r}`, now in 48-unit tiles) no longer match the
previous version. `G.World.WV = 2` (the previous version, without the field, counts as 1):
- guests send it with readiness: `{k:'rdy', on:0|1, wv}`;
- the host will not start while any guest has another `wv` or has not sent one (older
  clients), and tells who should reload the page;
- `start` carries `wv`; a guest that receives a `start` without it or with another one
  does not start, leaves the room and is told to reload.
No `--forzar` publish: players already in a run with the old version keep playing together.

Block 5 (2026-11-01) adds an optional trailing field `cb` to the host frame `f`: the calendar bosses beaten (not
legendaries). Guests earn tickets with the same clock as solo (`G.Tickets.fromHost(tk[0], their clock, cb)`, never ×10), and
also cap the `t1` that comes in `ov` at the end of the run the same way. A host without `cb` is treated as having `bo`.

`G.World.WV = 3` since block 6 (2026-11-01): the terrain is cleaned (no loose walls outside a 2×2 wall block) and grove
trees only stand on one colour of a checkerboard, so walls, trees and their `pb [tx,ty]` differ from WV 2. The tilesets
(`world/tileset.js`) only change the drawing and do not affect the network.

# Enemy state bits (2.0, block 4, 2026-10-31)

Enemy AI runs only on the host. Nothing new is sent per frame except three new bits in the
7th field of each `enemyList` entry (the status bits: 1 burning, 2 poisoned, 4 shielded,
8 slowed, 16 enraged boss); the number and order of the fields do not change:
- `32` underground (a digging enemy): a guest does not draw its sprite (only a mound on
  the ground layer) and leaves it out of its own grid, so it cannot touch or target it;
- `64` swimming (drawn half sunk);
- `128` a ghost inside a wall (drawn at 45 % alpha).
A guest of the previous 2.0 version ignores them: it sees the underground enemy walking
and may get its contact hit (decided by the guest's own device), as already happened with
bit 16. Hazards created by the new AI (a digger rising, a hop over an obstacle) are plain
`zone` hazards, which every version knows. No `wv` change: the terrain is the same.

# Player view size (2026-10-22)

The player state array (`myState`, sent by every player 15 times per second)
gains two trailing numbers: index 16 and 17 are the width and height, in world
units, of what that player's camera shows (the game can now be played in
portrait, so views differ). `readState` clamps them to 0..5000 and older clients
simply do not send them (0). The host uses them in `spawner.js` to place
spawns outside every player's own view (`ringPoint`, `seenByAnyone`); for a
player without them it assumes the long side of its own view in both axes.

# Host migration (block 8, 2026-12-11)

When the host leaves mid-run, the game no longer ends for everyone:

- **Leaving on purpose:** `leave()` sends the host event `['nh', successorUid]` instead of `['ov', {why:'host'}]`.
  The successor is the first room member (join order) that is still connected, responding and `direct`.
  An older client does not know `nh`; it keeps waiting and falls back to "lost connection to the host".
- **Dropping out:** guests wait `GRACE_MS` as before, but every 5 s they read `rooms/{id}/host`; if the room is
  gone (the host's `onDisconnect` removed it) they stop waiting. Each guest picks the same successor: the first
  member (excluding past hosts) that appeared in the host's last frame `p` (within 3 s), or itself.
- **Switch:** the successor writes `rooms/{oldId}-{uid8}` with `host`, `open:false` and every remaining member in
  `m` (allowed by the current rules: a new room whose `host` is the writer). Followers poll that room's `host`
  (readable by anyone signed in) for up to 40 s and move to it; signalling then runs as with any room.
- **State:** the successor turns its enemy copies into real enemies (`EnemyMgr.promoteRemote`: same ids, HP,
  behaviour; speed and XP from the clock), skips past calendar bosses (`Spawner.adopt`) and keeps the team clock,
  level and XP it already had from the host. Enemy and pickup id counters are bumped above every id seen from the
  old host, so new ids never collide with the copies other players hold.
- Not possible inside a rift arena or the Judgment (host-only state): the run ends as before.
