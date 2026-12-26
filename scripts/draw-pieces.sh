#!/usr/bin/env sh
# Draws the flat 2D pieces (original artwork) as SVG files: the classic set in the
# folder itself, the others in ink/ and simple/.
# Usage: sh scripts/draw-pieces.sh chess-gui/ui/images/flat
out="$1"
BASE='<path d="M23 91h54q4 0 4-4c0-8-6-11-11-13H30c-5 2-11 5-11 13q0 4 4 4z"/>'

pawn='<path d="M43 47c-1 12-5 20-13 28h40c-8-8-12-16-13-28z"/><path d="M39 45h22q3 0 3 3t-3 3H39q-3 0-3-3t3-3z"/><circle cx="50" cy="33" r="13"/>'
rook='<path d="M34 38l-3 37h38l-3-37z"/><path d="M27 17h11v7h7v-7h10v7h7v-7h11v17q0 5-5 5H32q-5 0-5-5z"/>'
bishop='<path d="M41 58c0 8-4 13-10 17h38c-6-4-10-9-10-17z"/><path d="M50 18c-10 8-18 18-18 28 0 7 4 11 9 14h18c5-3 9-7 9-14 0-4-1-8-3-12L53 47l-5-3 11-17c-3-4-6-7-9-9z"/><circle cx="50" cy="14" r="5.5"/>'
knight='<path d="M31 75c0-13 15-18 17-31-4 5-10 6-15 7-3 1-4 5-8 5-5 0-9-5-8-10 1-6 8-12 11-20 2-5 5-8 9-10l1-8 8 6c20 0 33 15 33 38 0 9-3 16-6 23z"/>'
queen='<path d="M29 62L18 31l14 15 4-24 14 22 14-22 4 24 14-15-11 31z"/><path d="M29 61h42l-4 14H33z"/><circle cx="17" cy="28" r="5.5"/><circle cx="36" cy="19" r="5.5"/><circle cx="64" cy="19" r="5.5"/><circle cx="83" cy="28" r="5.5"/>'
king='<path d="M46 9h8v7h7v8h-7v9h-8v-9h-7v-8h7z"/><path d="M50 40c5-9 14-11 21-9 9 2 14 10 11 19-2 7-8 12-13 17l-1 8H32l-1-8c-5-5-11-10-13-17-3-9 2-17 11-19 7-2 16 0 21 9z"/>'

# Details drawn on top: lines, eye.
eye='<circle cx="35" cy="33" r="2.6" fill="LINE" stroke="none"/><path d="M57 21c12 5 17 16 16 30" fill="none" stroke="SHADE" stroke-width="4"/>'
kingline='<path d="M50 41v17M32 66c11-4 25-4 36 0" fill="none"/>'
rookline='<path d="M36 38h28" fill="none"/>'

PAWNBASE='<path d="M28 91h44q4 0 4-4c0-7-5-10-9-12H33c-4 2-9 5-9 12q0 4 4 4z"/>'

draw() { # colour name body details
  width=3
  case $set-$1 in
    classic-white) light='#ffffff' dark='#d9d6d2' line='#474441' inner='#474441' shade='#e4e1dd' ;;
    classic-black) light='#63605d' dark='#474442' line='#2a2826' inner='#2a2826' shade='#777471' ;;
    ink-white) light='#ffffff' dark='#ffffff' line='#000000' inner='#000000' shade='none' width=4 ;;
    ink-black) light='#000000' dark='#000000' line='#000000' inner='#ffffff' shade='none' width=4 ;;
    simple-white) light='#fbf6ea' dark='#fbf6ea' line='#5b4a3a' inner='#5b4a3a' shade='none' ;;
    simple-black) light='#3b4a63' dark='#3b4a63' line='#1b2433' inner='#8fa3c4' shade='none' ;;
  esac
  base="$BASE"; [ "$2" = pawn ] && base="$PAWNBASE"
  [ "$set" = simple ] && base='<path d="M22 78h56v12H22z"/>'
  details=$(printf %s "$4" | sed "s/LINE/$inner/g; s/stroke=\"SHADE\"/stroke=\"$shade\"/g")
  cat > "$out/$1-$2.svg" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="20" y1="0" x2="82" y2="0"><stop offset="0.55" stop-color="$light"/><stop offset="1" stop-color="$dark"/></linearGradient></defs><g fill="url(#g)" stroke="$line" stroke-width="$width" stroke-linejoin="round" stroke-linecap="round">$3$base<g stroke="$inner">$details</g></g></svg>
SVG
}
for set in classic ink; do
  out="$1"; [ $set = ink ] && out="$1/ink"
  mkdir -p "$out"
  for c in white black; do
    draw $c pawn "$pawn" ''; draw $c rook "$rook" "$rookline"; draw $c bishop "$bishop" ''
    draw $c knight "$knight" "$eye"; draw $c queen "$queen" ''; draw $c king "$king" "$kingline"
  done
done

# The simple set: straight lines and plain shapes.
set=simple out="$1/simple"
mkdir -p "$out"
for c in white black; do
  draw $c pawn '<path d="M42 52h16l10 26H32z"/><circle cx="50" cy="40" r="15"/>' ''
  draw $c rook '<path d="M33 40h34v38H33z"/><path d="M25 18h12v9h7v-9h12v9h7v-9h12v24H25z"/>' ''
  draw $c bishop '<path d="M40 60h20l8 18H32z"/><path d="M50 14l20 30-10 18H40L30 44z"/>' '<path d="M50 30v20M42 40h16" fill="none"/>'
  draw $c knight '<path d="M34 78l12-28-16 8-10-12 20-22 4-12 10 8 22 16 4 42z"/>' '<circle cx="44" cy="34" r="3" fill="LINE" stroke="none"/>'
  draw $c queen '<path d="M30 78L16 28l19 20 15-32 15 32 19-20-14 50z"/>' '<path d="M31 66h38" fill="none"/>'
  draw $c king '<path d="M45 8h10v9h9v10h-9v11H45V27h-9V17h9z"/><path d="M22 40h56l-10 38H32z"/>' '<path d="M31 66h38" fill="none"/>'
done
