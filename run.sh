#!/usr/bin/env bash
# One publisher, one public moq-relay image, and several viewers, each in its own network namespace.
# Viewer 1's link drops from 5 to 1 Mbit/s between 10 s and 25 s. The others keep 50 Mbit/s.
# Usage: sudo ./run.sh <output directory> <viewers> [protocol version]
set -euo pipefail
out=$1 viewers=$2; [ -n "${3:-}" ] && export VERSION=$3
mkdir -p "$out"
bin=${BIN:-$PWD/target/release/moq-relay-fanout-check} SECS=40
image=moqdev/moq-relay@sha256:44b75b094ae8013a38ff0c35bf30af5d3575d7bb1050296f91c8350fd306d2b8
if [ -z "${RELAY:-}" ]; then
  docker run -d --rm --name relay --network host $image --listen 0.0.0.0:4443 --listen-tls-generate lab.test --auth-public "" >/dev/null
  trap 'docker logs relay > "$out/relay.log" 2>&1; docker kill relay >/dev/null' EXIT
else
  $RELAY --listen 0.0.0.0:4443 --listen-tls-generate lab.test --auth-public "" > "$out/relay.log" 2>&1 & rp=$!
  trap 'kill $rp' EXIT
fi
sleep 2
link() { # name, number, rate
  ip netns add "$1"
  ip link add "h$1" type veth peer name "n$1" netns "$1"
  ip addr add "10.8.$2.1/24" dev "h$1"; ip link set "h$1" up
  ip -n "$1" addr add "10.8.$2.2/24" dev "n$1"; ip -n "$1" link set "n$1" up
  ethtool -K "h$1" tso off gso off gro off >/dev/null; ip netns exec "$1" ethtool -K "n$1" tso off gso off gro off >/dev/null
  tc qdisc add dev "h$1" root handle 1: tbf rate "$3" burst 5000 limit 50000
  tc -n "$1" qdisc add dev "n$1" root netem delay 40ms
}
link pub 100 50mbit
for i in $(seq 1 "$viewers"); do link "v$i" "$i" "$([ "$i" = 1 ] && echo 5mbit || echo 50mbit)"; done
bytes() { cat "/sys/class/net/h$1/statistics/${2}_bytes"; }
ip netns exec pub "$bin" publish https://10.8.100.1:4443 $SECS & pp=$!
sleep 1; pids=()
for i in $(seq 1 "$viewers"); do ip netns exec "v$i" "$bin" view "https://10.8.$i.1:4443" $((SECS - 2)) > "$out/v$i.csv" & pids+=($!); done
sleep 9; tc qdisc change dev hv1 root handle 1: tbf rate 1mbit burst 5000 limit 50000; date +%s%6N > "$out/slow"
sleep 15; tc qdisc change dev hv1 root handle 1: tbf rate 5mbit burst 5000 limit 50000; date +%s%6N > "$out/fast"
for p in "${pids[@]}"; do wait "$p"; done; wait $pp
{ echo "into_relay $(bytes pub rx)"; t=0; for i in $(seq 1 "$viewers"); do t=$((t + $(bytes "v$i" tx))); done; echo "out_of_relay $t"; } > "$out/bytes"
ip netns del pub; for i in $(seq 1 "$viewers"); do ip netns del "v$i"; done
