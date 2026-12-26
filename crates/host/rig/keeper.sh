#!/bin/sh
# Ends what a test started once the test is over, however that came about: a core goes on without the one who started
# it, and a test that is killed has no time to stop it.
#
#   keeper.sh CORE FOLDER...
#
# CORE is the program that keeps terminals, or empty for a test without one. It is started and stopped in this
# script's environment. The FOLDERs are removed at the end.
#
# It says `ready`, and then reads what the test says, a line each:
#
#   server PID   this server of the test runs now
#   program PID  this command of Hopper runs now, such as `hopper install`. Without a PID, none does
#   done         the test has stopped its servers
#
# When the test ends without `done`, the pipe closes. At the end it says `stopped`, unless the core did not stop.
#
# Nobody who ends the test may end this with it. Some end a process group, so whoever starts this puts it in one of its
# own. Others, such as pnpm, end every descendant, so the script goes on in the background and what was started ends.

# In a process of its own, since a test that is gone reads nothing, and writing to it would end the script.
say() {
  (echo "$1") 2>/dev/null
}

# Whether the program that holds this core's terminals runs. Its socket is in this core's own folder, and a killed one
# leaves that behind.
held() {
  for socket in "$XDG_RUNTIME_DIR/herdr-core/$HC_SESSION".holder.*.sock; do
    [ -e "$socket" ] || continue
    case $(ps -axww -o command=) in
      *"$socket"*) return 0 ;;
    esac
  done
  return 1
}

# Has nothing left that serves the terminals, or that could: while a core restarts there is none to stop, and what holds
# its terminals starts one a few seconds later. So a core has to be found and stopped, and then neither may be there.
stop() {
  found=
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    case $("$core" server stop --json 2>/dev/null) in
      *'"stopped":true'*) found=yes ;;
      *'"stopped":false'*)
        [ -z "$found" ] || held || return 0
        # It takes over the terminals that are held, and ends them when it is stopped.
        "$core" server start </dev/null >/dev/null 2>&1
        ;;
      # It is restarting.
      *) sleep 0.2 ;;
    esac
  done
  return 1
}

finish() {
  # First the server, which would start a core that is gone. Its number may be another program's by now.
  if [ -n "$server" ]; then
    case $(ps -ww -o command= -p "$server") in
      *" serve") kill -s KILL "$server" ;;
    esac
  fi
  # An install goes on without its test, and only once it has ended is all there that has to go. Each of its own waits
  # has an end, and this one is longer.
  if [ -n "$program" ]; then
    for _ in $(seq 600); do
      kill -s 0 "$program" 2>/dev/null || break
      sleep 0.2
    done
  fi
  # One that was installed is the login service's, which would start it again.
  if [ -n "$HOPPER_HOME" ] && [ -x "$HOPPER_HOME/bin/hopper" ]; then
    "$HOPPER_HOME/bin/hopper" uninstall --stop-agents >/dev/null
  fi
  stopped=stopped
  if [ -n "$core" ]; then
    stop || stopped=
  fi
  # What has just ended may still have written a file meanwhile.
  for _ in 1 2 3 4 5; do
    rm -rf "$@" 2>/dev/null && break
    sleep 0.2
  done
  [ -z "$stopped" ] || say stopped
}

keep() {
  core=$1
  shift
  server=
  program=
  if [ -n "$core" ] && ! "$core" server start </dev/null >/dev/null; then
    finish "$@" >/dev/null
    return
  fi
  say ready
  while read -r what pid; do
    case $what in
      server) server=$pid ;;
      program) program=$pid ;;
      done)
        server=
        program=
        break
        ;;
    esac
  done
  finish "$@"
}

# A shell gives what it puts in the background no input, unless it is told which.
exec 3<&0
keep "$@" <&3 3<&- &
