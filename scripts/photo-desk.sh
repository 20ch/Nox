#!/usr/bin/env bash
# CI photos and short films of the lyrics on the desktop, with an invented song.
# Usage: photo-desk.sh <stage helper> <output directory>
set -euo pipefail
stage="$1"
out="$2"
mkdir -p "$out"
close() {
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
}
"$stage" wallpaper "$PWD/docs/assets/samples/desk.jpg"
"$stage" leave
sleep 2
# Real clicks, in points from the top centre: the note, the second style, the note again.
target/debug/nox --show=music -Look Stomp &
pid=$!
sleep 3
step=1
for spot in "102 39" "-17 97" "102 39"; do
  # shellcheck disable=SC2086
  "$stage" click $spot
  sleep 1.5
  screencapture -x "$out/desk-click-$step.png"
  step=$((step + 1))
done
close
"$stage" leave
for style in Stomp Tower Rush Fisheye Elastic Sticker Quote; do
  screencapture -v -V 9 "$out/desk-$style.mov" &
  film=$!
  sleep 1.5
  target/debug/nox --show="desk-$style" &
  pid=$!
  sleep 3
  screencapture -x "$out/desk-$style.png"
  # A debug build on a machine without a graphics chip: only good to compare styles.
  echo "$style $(top -l 2 -s 2 -pid "$pid" -stats cpu | tail -1)% CPU" | tee -a "$out/desk-cpu.txt"
  wait "$film" || true
  close
done
