# moq-relay-fanout-check

Two questions about one relay between a live source and its viewers, asked of a real Media over QUIC implementation
(the public `moqdev/moq-relay` 0.22.6 image and the `moq-tokio` 0.22.6 client):

1. When ten people watch the same video, does the source send it to the relay once or ten times?
2. When one viewer's link gets slow, do the other viewers fall behind too?

## Setup

- Video 30 fps, 2.5 Mbit/s, 40 s, one group per second. The payload is random bytes, so the relay has nothing to read in it.
- Source, relay and viewers run on one machine; source and each viewer sit in their own Linux network namespace.
- Viewer 1: 5 Mbit/s, then 1 Mbit/s from about 10 s to 25 s, then 5 Mbit/s. Everyone else: 50 Mbit/s. 40 ms added on the way back to the relay.
- Viewers ask for the live edge and give up on a group once it is 1 s behind.
- Every case runs with moq-lite-07 (the default) and with the IETF draft `moq-transport-22`.

## Decided before measuring

- 1: "once" means the bytes into the relay with ten viewers are within 10 % of the bytes with one viewer, on every runner.
- 2: "the others are not affected" means their worst age stays under 0.5 s on every runner while viewer 1's exceeds 1 s.
- Ten viewers are run twice per protocol to see the spread.

A three-viewer smoke test on a laptop was only used to check the program. Run 52973596580 is not used: one of its ten runners stopped between cases because the previous relay container had not been removed yet. The script was fixed and everything was run again.

## What this cannot say

- Not a capacity benchmark. One relay only, no relay-to-relay hop, no real encoder or player, no random loss.

## Run

`cargo build --release && sudo ./run.sh out 10 && python3 analyze.py out`
