#!/bin/sh
# ath-test.sh [frames-file] [seconds] [gap-ms]
#
# Runs MakerAthena against the Maker over RFCOMM channel 5 and prints a
# timestamped transcript of the session.
#
# Frames file: one hex body per line.
#   '#' comment, '!' send unencrypted,
#   '@go'      blink the Go light and wait for the Cricut button
#   '@any'     wait for any button press and report which bit
#   '@clear'   clear latched button presses
#   '@lights XX YY'   send SetLights
#
#   CRICUT_MAKER_ADDR=AA:BB:CC:DD:EE:FF ath-test.sh /tmp/ath-poll.txt 40
#   CRICUT_MAKER_ADDR=AA:BB:CC:DD:EE:FF ath-test.sh /tmp/ath-pen.txt 150 400
#
# Quit Design Space first: it holds the same RFCOMM link.

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
APP="$HERE/../build/MakerAthena.app"
FRAMES="${1:-/tmp/ath-poll.txt}"
SECS="${2:-40}"
GAP="${3:-400}"
LOG=/tmp/athena.log

[ -n "${CRICUT_MAKER_ADDR:-}" ] || { echo "set CRICUT_MAKER_ADDR to the Maker's MAC"; exit 1; }

: > "$LOG"
open -n -W "$APP" --args --addr "$CRICUT_MAKER_ADDR" --channel 5 --seconds "$SECS" \
     --send-file "$FRAMES" --gap "$GAP" --go-timeout 180

echo "--- $FRAMES"
python3 -I "$HERE/ath-report.py" < "$LOG"
