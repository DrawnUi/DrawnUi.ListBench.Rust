#!/bin/sh
# Runs every check on the Android phone adb sees, one cold launch per check, and prints the result lines.
# Same protocol and the same flings as dev/run-all.sh of DrawnUi.ListBench and DrawnUi.ListBench.Flutter.
#   dev/run-all.sh [rounds] [list|loadmore]   (both by default)
set -e
P=com.drawnui.listbench_rust
A=$P/com.google.androidgamesdk.GameActivity
ROUNDS=${1:-1}
ONLY=${2:-}
LOG=$(mktemp)
# the app's lines are streamed to a file: the phone's small log buffer drops them under system log spam
wait_for() { timeout "$2" sh -c "until grep -q \"$1\" $LOG; do sleep 0.5; done" || echo "  timed out waiting for: $1"; }

check() { # mode rows
  adb shell am force-stop $P
  adb logcat -c
  : > $LOG
  adb logcat -s listbench:I > $LOG &
  LOGPID=$!
  adb shell setprop debug.listbench "$1,$2"
  adb shell am start -n $A >/dev/null
  case "$1" in
    loadmore)
      wait_for "LISTBENCH scroll ready" 60
      for i in $(seq 1 16); do adb shell input swipe 540 1900 540 500 100; sleep 0.45; done
      wait_for "LISTBENCH autorun done" 30 ;;
    *) wait_for "LISTBENCH autorun done" 300 ;;
  esac
  kill $LOGPID 2>/dev/null || true
  echo "== $1 $2"
  grep -E 'LISTBENCH (scroll|loadmore) kind' $LOG | sed 's/.*LISTBENCH /  /'
}

for r in $(seq 1 $ROUNDS); do
  [ "$ONLY" = loadmore ] || for rows in even uneven; do check list $rows; done
  [ "$ONLY" = list ] || for rows in even uneven; do check loadmore $rows; done
done

adb shell am force-stop $P
adb shell setprop debug.listbench off
