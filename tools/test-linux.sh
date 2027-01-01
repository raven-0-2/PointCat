#!/bin/bash
# Only run on a private virtual display. The test moves no physical pointer.
set -eu
if [[ "$#" -eq 0 ]]; then
    export POINTCAT_EXE=$(realpath "${POINTCAT_EXE:-src-tauri/target/release/pointcat}")
    test -x "$POINTCAT_EXE"
    export XDG_RUNTIME_DIR=$(mktemp -d)
    export XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config"
    export XDG_CACHE_HOME="$XDG_RUNTIME_DIR/cache"
    export XDG_DATA_HOME="$XDG_RUNTIME_DIR/data"
    export WEBKIT_DISABLE_DMABUF_RENDERER=1 LIBGL_ALWAYS_SOFTWARE=1 GDK_BACKEND=x11
    unset WAYLAND_DISPLAY
    for mode in x11 wayland; do
        XDG_SESSION_TYPE=$mode dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1000x24 +extension Composite' bash "$0" "$mode"
    done
    exit
fi
[[ $DISPLAY == :[0-9]* && -n "${XVFB_RUN:-${XAUTHORITY:-}}" ]]
openbox >"$XDG_RUNTIME_DIR/openbox" 2>&1 &
wm=$!
xcompmgr >"$XDG_RUNTIME_DIR/compositor" 2>&1 &
compositor=$!
sleep .8
"$POINTCAT_EXE" --settings >"$XDG_RUNTIME_DIR/app" 2>&1 &
app=$!
cleanup(){
    kill "$app" "$wm" "$compositor" 2>/dev/null || :
    wait "$app" 2>/dev/null || :
    tail -8 "$XDG_RUNTIME_DIR/app"
}
trap cleanup EXIT
visible(){ xdotool search --onlyvisible --all --pid "$app" --name '^PointCat$'|head -1; }
check(){
    local id X Y WIDTH HEIGHT
    sleep .45
    id=$(visible)
    [[ -n $id ]] || { echo 'Missing overlay'; exit 1; }
    X=$(xdotool getwindowgeometry --shell "$id"|sed -n 's/^X=//p')
    Y=$(xdotool getwindowgeometry --shell "$id"|sed -n 's/^Y=//p')
    [[ $((X+128)) == "$1" && $((Y+128)) == "$2" ]] || { echo "Position failed $X $Y"; exit 1; }
    echo "$XDG_SESSION_TYPE: exact marker at $1 $2"
}
bus(){ gdbus call --session --dest local.pointcat.Desktop --object-path /local/pointcat/Desktop --method "local.pointcat.Desktop.$@"; }
sleep 4
xdotool search --onlyvisible --all --pid "$app" --name '^PointCat Settings$' >/dev/null
if [[ $1 == x11 ]]; then
    xdotool mousemove 714 560
    check 714 560
    first=$(pgrep -P "$app" -x pointcat)
    [[ -n $first ]]
    xdotool key ctrl+alt+c
    sleep .65
    [[ -z $(visible) ]]
    xdotool mousemove 51 165
    xdotool key ctrl+alt+c
    sleep 1
    check 51 165
    kill -KILL "$first"
    sleep 1
    second=$(pgrep -P "$app" -x pointcat)
    [[ -n $second && $second != "$first" ]]
    echo 'Replaced the test watchdog'
    xdotool mousemove 1594 995
    check 1594 995
    timeout 5 "$POINTCAT_EXE" --settings
    sleep .5
    [[ $(xdotool search --onlyvisible --all --pid "$app" --name '^PointCat Settings$'|wc -l) == 1 ]]
    echo 'One controller and one settings window'
    kill -STOP "$app"
    sleep 1.8
    kill -CONT "$app"
    sleep 1
    third=$(pgrep -P "$app" -x pointcat)
    [[ -n $third && $third != "$second" ]]
    echo 'Stalled controller released its cursor lease'
    kill -KILL "$app"
    sleep .7
    if kill -0 "$third" 2>/dev/null;then echo 'Orphaned watchdog';exit 1;fi
    echo 'Watchdog exited after controller failure'
else
    # Exercise the adapter protocol without pretending Xvfb is a Wayland compositor.
    [[ $(bus Active) == '(true,)' ]]
    bus Pointer '[718,505,1,0]'
    check 718 505
    bus Pointer '[36,22,0,-120]'
    check 36 22
    sleep 2
    [[ -z $(visible) ]]
    bus Toggle
    [[ $(bus Active) == '(false,)' ]]
    bus Toggle
    [[ $(bus Active) == '(true,)' ]]
    echo 'Wayland adapter disconnect, pause and resume passed'
fi
