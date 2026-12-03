#!/usr/bin/env bash
[ -n "${BASH_VERSION:-}" ] || exec /bin/bash "$0" "$@"
URL="${NUXIVA_KIOSK_URL:-http://127.0.0.1/}"
BASE="${URL%/}"
PROFILE="$HOME/.config/nuxiva-chromium"
LOG="$HOME/.cache/nuxiva-kiosk.log"
mkdir -p "$(dirname "$LOG")" "$PROFILE/Default"
exec >>"$LOG" 2>&1
echo "[$(date -Is)] Avvio sessione kiosk su $URL"

xset s off s noblank -dpms
xsetroot -solid '#02040a' 2>/dev/null || true

openbox &
unclutter -idle 3 -root &

if pkill -u "$(id -u)" -f "user-data-dir=$PROFILE" 2>/dev/null; then
    echo "[$(date -Is)] Chiuso un Chromium rimasto da una sessione precedente"
    sleep 2
fi

BOOT_WAIT_SECONDS="${NUXIVA_KIOSK_BOOT_WAIT:-30}"
RECOVERY_DOWN_SECONDS=10

server_responding() {
    curl -fs -o /dev/null --max-time 2 "$BASE/healthz" 2>/dev/null || \
    curl -fs -o /dev/null --max-time 2 "$BASE/" 2>/dev/null
}

healthy() {
    server_responding
}

waited=0
until server_responding; do
    if [ "$waited" -ge "$BOOT_WAIT_SECONDS" ]; then
        echo "[$(date -Is)] Server non ancora pronto dopo ${BOOT_WAIT_SECONDS}s: apro comunque Chromium, il watchdog ricaricherà"
        break
    fi
    sleep 2
    waited=$((waited + 2))
done
if [ "$waited" -lt "$BOOT_WAIT_SECONDS" ]; then
    echo "[$(date -Is)] Server Nuxiva pronto dopo ${waited}s"
fi

ENV_FILE="${NUXIVA_ENV_FILE:-/etc/nuxiva/nuxiva.env}"
SOFTWARE_DRIVERS=" bochs bochs-drm qxl cirrus cirrus-qemu simpledrm simplefb efifb vesafb vmwgfx virtio_gpu virtio-gpu hyperv_drm hyperv_fb vboxvideo mgag200 ast "

env_value() {
    local val="${!1:-}" file_val
    if [ -r "$ENV_FILE" ]; then
        file_val=$(sed -n "s/^$1=//p" "$ENV_FILE" 2>/dev/null | tail -n 1 | tr -d "\"'[:space:]")
        [ -n "$file_val" ] && val="$file_val"
    fi
    printf '%s' "$val"
}

display_driver() {
    local status card
    for status in /sys/class/drm/card*-*/status; do
        [ -f "$status" ] && grep -qi '^connected' "$status" 2>/dev/null || continue
        card="${status%/*}"
        card="${card%-*}"
        basename "$(readlink -f "$card/device/driver" 2>/dev/null)" 2>/dev/null
        return
    done
}

render_mode() {
    local wanted driver
    wanted=$(env_value NUXIVA_KIOSK_RENDER)
    case "${wanted,,}" in
        gpu|light) printf '%s' "${wanted,,}"; return ;;
    esac
    driver=$(display_driver)
    if [ -z "$driver" ] || [[ "$SOFTWARE_DRIVERS" == *" $driver "* ]] || ! compgen -G "/dev/dri/renderD*" >/dev/null; then
        printf 'light'
    else
        printf 'gpu'
    fi
}

RENDER_MODE=$(render_mode)
if [ "$RENDER_MODE" = light ]; then
    RENDER_FLAGS=(--disable-gpu --disable-gpu-compositing --disable-smooth-scrolling --force-prefers-reduced-motion)
else
    RENDER_FLAGS=(--enable-gpu-rasterization --ignore-gpu-blocklist)
fi
echo "[$(date -Is)] Modalità di disegno del display: $RENDER_MODE (driver: $(display_driver || true))"

outputs() { xrandr --query 2>/dev/null | awk '/ connected/{print $1}'; }

arrange() {
    local prev="" out primary
    primary=$(xrandr --query 2>/dev/null | awk '/ connected primary/{print $1; exit}')
    for out in $primary $(outputs | grep -vx "${primary:-__none__}"); do
        if [ -z "$prev" ]; then xrandr --output "$out" --auto --primary --pos 0x0
        else xrandr --output "$out" --auto --right-of "$prev"; fi
        prev="$out"
    done
}

monitors() {
    xrandr --listmonitors 2>/dev/null | awk 'NR > 1 {
        split($3, a, /[\/x+]/); primary = ($2 ~ /\*/) ? 0 : 1
        print primary, a[5], a[6], a[1], a[3]
    }' | sort -k1,1n -k2,2n
}

signature() { xrandr --query 2>/dev/null | grep -E ' connected|\*' | md5sum | cut -c1-12; }

window() {
    local n="$1" x="$2" y="$3" w="$4" h="$5" url profile
    if [ "$n" -eq 0 ]; then url="$BASE/?x=$x"; profile="$PROFILE"
    else url="$BASE/screen?n=$n&x=$x"; profile="$PROFILE-screen$n"; fi
    mkdir -p "$profile/Default"
    rm -rf "$profile/Default/Sessions" "$profile/Default/Current Session" "$profile/Default/Current Tabs" \
           "$profile/Default/Last Session" "$profile/Default/Last Tabs" 2>/dev/null
    rm -f "$profile/SingletonLock" "$profile/SingletonSocket" "$profile/SingletonCookie" 2>/dev/null || true
    while true; do
        sed -i 's/"exited_cleanly":false/"exited_cleanly":true/; s/"exit_type":"[^"]*"/"exit_type":"Normal"/' \
            "$profile/Default/Preferences" 2>/dev/null || true
        rm -f "$profile/SingletonLock" "$profile/SingletonSocket" "$profile/SingletonCookie" 2>/dev/null || true
        chromium \
            --kiosk "$url" \
            --user-data-dir="$profile" \
            --window-position="$x,$y" \
            --window-size="$w,$h" \
            --no-first-run \
            --no-default-browser-check \
            --noerrdialogs \
            --disable-infobars \
            --disable-session-crashed-bubble \
            --lang=it \
            --disable-features=Translate,TranslateUI,MediaRouter,OverscrollHistoryNavigation \
            --disable-pinch \
            --overscroll-history-navigation=0 \
            --password-store=basic \
            --autoplay-policy=no-user-gesture-required \
            --use-fake-ui-for-media-stream \
            --enable-speech-dispatcher \
            "${RENDER_FLAGS[@]}" \
            --check-for-update-interval=31536000
        echo "[$(date -Is)] Chromium dello schermo $n terminato (codice $?), riavvio tra 2s"
        sleep 2
    done
}

PIDS=()
start_all() {
    local n=0 primary x y w h
    arrange
    while read -r primary x y w h; do
        [ -n "$w" ] || continue
        echo "[$(date -Is)] Schermo $n: ${w}x${h} in ${x},${y}"
        window "$n" "$x" "$y" "$w" "$h" &
        PIDS+=("$!")
        n=$((n + 1))
    done < <(monitors)
    if [ "$n" -eq 0 ]; then
        window 0 0 0 1920 1080 &
        PIDS+=("$!")
    fi
}

stop_all() {
    local pid
    for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null; done
    PIDS=()
    pkill -f "user-data-dir=$PROFILE" 2>/dev/null
    sleep 2
}

trap 'stop_all; exit 0' TERM INT
start_all
current=$(signature)
down_since=0
while true; do
    sleep 5
    if [ "$(outputs | wc -w)" -eq 0 ]; then
        echo "[$(date -Is)] Nessuno schermo collegato rilevato: arresto sessione grafica per liberare memoria"
        stop_all
        exit 0
    fi
    next=$(signature)
    if [ "$next" != "$current" ]; then
        echo "[$(date -Is)] Monitor cambiati: riorganizzo le finestre"
        sleep 2
        stop_all
        start_all
        current=$(signature)
    fi
    if healthy; then
        if [ "$down_since" -gt 0 ] && [ $(( $(date +%s) - down_since )) -ge "$RECOVERY_DOWN_SECONDS" ]; then
            echo "[$(date -Is)] Server tornato disponibile: ricarico le finestre"
            stop_all
            start_all
        fi
        down_since=0
    elif [ "$down_since" -eq 0 ]; then
        down_since=$(date +%s)
        echo "[$(date -Is)] Server non raggiungibile: attendo il ritorno"
    fi
done
