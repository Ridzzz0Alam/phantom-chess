#!/usr/bin/env sh
# Draws the flat 2D pieces (original artwork) as SVG files.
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
  case $1 in
    white) light='#ffffff' dark='#d9d6d2' line='#474441' shade='#e4e1dd' ;;
    black) light='#63605d' dark='#474442' line='#2a2826' shade='#777471' ;;
  esac
  base="$BASE"; [ "$2" = pawn ] && base="$PAWNBASE"
  details=$(printf %s "$4" | sed "s/LINE/$line/g; s/SHADE/$shade/g")
  cat > "$out/$1-$2.svg" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="20" y1="0" x2="82" y2="0"><stop offset="0.55" stop-color="$light"/><stop offset="1" stop-color="$dark"/></linearGradient></defs><g fill="url(#g)" stroke="$line" stroke-width="3" stroke-linejoin="round" stroke-linecap="round">$3$base$details</g></svg>
SVG
}
for c in white black; do
  draw $c pawn "$pawn" ''; draw $c rook "$rook" "$rookline"; draw $c bishop "$bishop" ''
  draw $c knight "$knight" "$eye"; draw $c queen "$queen" ''; draw $c king "$king" "$kingline"
done
