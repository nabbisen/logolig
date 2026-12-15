#!/usr/bin/env bash
# RFC 037 (job B3): the Windows program must open no console window. Reads the subsystem field of a
# PE executable and fails unless it is 2 (Windows GUI); 3 is a console program, for which Windows
# opens a console window when it is started from Explorer or the Start menu.
#
# Usage: scripts/pe-gui.sh FILE.exe
set -euo pipefail

file=${1:?usage: pe-gui.sh FILE.exe}
[ -f "$file" ] || { echo "pe-gui: no such file: $file" >&2; exit 2; }

# The unsigned little-endian number of $2 bytes at offset $1.
number() {
  local -a bytes
  local value=0 i
  read -r -a bytes <<<"$(od -An -v -tu1 -j "$1" -N "$2" "$file" 2>/dev/null | tr '\n' ' ')"
  [ "${#bytes[@]}" -eq "$2" ] || { echo "pe-gui: $file is too short to be a PE file" >&2; return 2; }
  for ((i = $2 - 1; i >= 0; i--)); do value=$((value * 256 + bytes[i])); done
  echo "$value"
}

# The DOS header says "MZ" and, at 0x3C, where the PE header is; that says "PE\0\0".
[ "$(number 0 2)" -eq $((0x5A4D)) ] || { echo "pe-gui: $file is not an executable (no MZ)" >&2; exit 2; }
pe=$(number 60 4)
[ "$(number "$pe" 4)" -eq $((0x4550)) ] || { echo "pe-gui: $file has no PE header" >&2; exit 2; }

# The optional header follows the signature (4 bytes) and the file header (20); the subsystem is at
# its byte 68, in PE32 and PE32+ alike.
magic=$(number $((pe + 24)) 2)
[ "$magic" -eq $((0x10B)) ] || [ "$magic" -eq $((0x20B)) ] ||
  { echo "pe-gui: $file has an unknown optional header" >&2; exit 2; }
subsystem=$(number $((pe + 92)) 2)

if [ "$subsystem" -ne 2 ]; then
  echo "pe-gui: $file has subsystem $subsystem, not 2 (Windows GUI): it would open a console window" >&2
  exit 1
fi
echo "pe-gui: ok ($file: subsystem 2, Windows GUI)"
