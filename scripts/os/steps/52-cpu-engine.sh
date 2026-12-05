#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"

BASE="/opt/nuxiva-cpu-engine"
SRC="$BASE/src"
HOME_DIR="$BASE/home"
MODELS="$HOME_DIR/models"
ENGINE_USER=nuxiva-cpu
PINS="$NUXIVA_DIR/scripts/os/cpu-engine/pins.env"
UNIT_SRC="$NUXIVA_DIR/scripts/os/systemd/nuxiva-cpu-engine.service"
UNIT=/etc/systemd/system/nuxiva-cpu-engine.service
ENV_FILE=/etc/nuxiva/cpu-engine.env
STATE="$NUXIVA_STATE/cpu-engine"
MARKER="$STATE/installed.json"
START_FAILURES="$STATE/start-failures"
# Start failures in a row before the build itself is suspected and redone.
MAX_START_FAILURES=3
BENCH="$STATE/bench.json"
BENCH_TOOL="$NUXIVA_DIR/scripts/bench/cpu_engine_bench.py"
PORT=18081

. "$PINS"

mode() { echo "${NUXIVA_CPU_ENGINE:-auto}"; }

simd_ok() {
    local flags
    flags=$(grep -m1 '^flags' /proc/cpuinfo 2>/dev/null || true)
    case " $flags " in
        *" avx512f "*" avx512bw "*" avx512vl "*" avx512_vnni "*" avx512_vbmi "*) return 0 ;;
    esac
    [[ " $flags " == *" avx2 "* && " $flags " == *" fma "* && " $flags " == *" bmi2 "* ]]
}

wanted() {
    [ "$(mode)" != "off" ] || return 1
    [ "$(mode)" = "force" ] && return 0
    has_usable_gpu && return 1
    simd_ok || return 1
    [ "$(ram_mb)" -ge 7600 ] || return 1
    ! local_llm_disabled
}

threads() {
    local n
    n=$(nproc)
    [ "$n" -gt 1 ] && echo "$n" || echo 1
}

engine_ok() { curl -fsS --max-time 3 "http://127.0.0.1:$PORT/health" >/dev/null 2>&1; }

sha_ok() {
    local file=$1 expected=$2
    [ -f "$file" ] && [ "$(sha256sum "$file" | cut -d' ' -f1)" = "$expected" ]
}

hf_url() { echo "https://huggingface.co/$1/resolve/$2/$3"; }

fetch_verified() {
    local repo=$1 revision=$2 file=$3 sha=$4 bytes=$5 dest=$6 label=$7 base_pct=$8 span=$9
    sha_ok "$dest" "$sha" && return 0
    rm -f "$dest"
    retry 3 10 download_file "$dest" "$(hf_url "$repo" "$revision" "$file")" "$label" "$base_pct" "$span" || return 1
    [ "$(stat -c %s "$dest")" = "$bytes" ] || { rm -f "$dest"; return 1; }
    sha_ok "$dest" "$sha" || { rm -f "$dest"; return 1; }
}

fetch_source() {
    local head
    head=$(git -C "$SRC" rev-parse HEAD 2>/dev/null || true)
    [ "$head" = "$ENGINE_COMMIT" ] && return 0
    rm -rf "$SRC"
    git init -q "$SRC" || return 1
    git -C "$SRC" fetch -q --depth 1 "$ENGINE_URL" "$ENGINE_COMMIT" || return 1
    git -C "$SRC" checkout -q FETCH_HEAD || return 1
    [ "$(git -C "$SRC" rev-parse HEAD)" = "$ENGINE_COMMIT" ] || return 1
    grep -q "^FORK_SHA=$FORK_COMMIT\$" "$SRC/install.sh"
}

ensure_user() {
    getent group "$ENGINE_USER" >/dev/null || groupadd -r "$ENGINE_USER"
    id -u "$ENGINE_USER" >/dev/null 2>&1 || useradd -r -g "$ENGINE_USER" -s /usr/sbin/nologin -M -d "$HOME_DIR" "$ENGINE_USER"
}

build_engine() {
    apt_install build-essential cmake git || return 1
    install -d -m 0750 -o "$ENGINE_USER" -g "$ENGINE_USER" "$HOME_DIR" "$MODELS"
    local -a extra=("HOME=$HOME_DIR" "OPENSET_LLM_HOME=$HOME_DIR")
    local var
    for var in HF_ENDPOINT HF_TOKEN OPENSET_LLM_BIN_URL OPENSET_LLM_RELEASE_URL; do
        [ -n "${!var:-}" ] && extra+=("$var=${!var}")
    done
    (cd "$HOME_DIR" && as_user "$ENGINE_USER" "${extra[@]}" -- bash "$SRC/install.sh")
}

write_marker() {
    local tmp
    tmp=$(mktemp)
    printf '{"engine_commit":"%s","base_sha256":"%s","draft_sha256":"%s"}\n' "$ENGINE_COMMIT" "$BASE_SHA256" "$DRAFT_SHA256" > "$tmp"
    install -D -m 0644 "$tmp" "$MARKER"
    rm -f "$tmp"
}

marker_current() {
    [ -f "$MARKER" ] && grep -q "\"engine_commit\":\"$ENGINE_COMMIT\"" "$MARKER" && grep -q "\"base_sha256\":\"$BASE_SHA256\"" "$MARKER" \
        && [ -x "$HOME_DIR/bin/llama-server" ] && [ -f "$MODELS/model.gguf" ]
}

# The engine's install.sh grafts base.gguf and the sidecar into model.gguf, then deletes both.
# A model.gguf made from other pinned weights is dropped, so it is fetched again; the current one
# is kept, so a rebuild never downloads 6 GB again for nothing.
models_needed() {
    if [ -f "$MARKER" ] && ! grep -q "\"base_sha256\":\"$BASE_SHA256\"" "$MARKER"; then
        rm -f "$MODELS/model.gguf" "$MODELS/no-mtp"
    fi
    [ ! -f "$MODELS/model.gguf" ]
}

# A service that does not answer is not a broken build: the build is redone only after
# $MAX_START_FAILURES failed starts in a row.
start_failed() {
    local count
    count=$(( $(cat "$START_FAILURES" 2>/dev/null || echo 0) + 1 ))
    mkdir -p "$STATE"
    echo "$count" > "$START_FAILURES"
    [ "$count" -ge "$MAX_START_FAILURES" ] && rm -f "$MARKER" "$START_FAILURES"
    return 0
}

write_env() {
    # write_if_changed answers 1 when the file is already right: that is not an error.
    printf 'NUXIVA_CPU_ENGINE_THREADS=%s\n' "$(threads)" | write_if_changed "$ENV_FILE" 0640 || true
}

measure() {
    [ -f "$BENCH_TOOL" ] || return 0
    command -v python3 >/dev/null 2>&1 || return 0
    local -a bench=(timeout 900 python3 -I "$BENCH_TOOL" --engine "http://127.0.0.1:$PORT" --ollama "$(get_ollama_url)"
                    --model "${NUXIVA_LLM_MODEL:-}" --out "$BENCH")
    # The engine works already: the comparison with Ollama only refines the choice later, and on a
    # slow processor it takes many minutes. It runs on its own, at the lowest priority, so the
    # installation ends now and a conversation is not slowed down; the policy reads bench.json
    # whenever it appears. One measurement at a time: a running one is left alone.
    if command -v systemd-run >/dev/null 2>&1; then
        systemctl is-active --quiet nuxiva-cpu-bench && return 0
        systemd-run --quiet --collect --unit nuxiva-cpu-bench -p Nice=19 -p IOSchedulingClass=idle "${bench[@]}" \
            || warn "Misura del motore CPU non avviata: la scelta resta sul criterio del processore"
        return 0
    fi
    "${bench[@]}" || warn "Misura del motore CPU non riuscita: la scelta resta sul criterio del processore"
}

get_ollama_url() { echo "${NUXIVA_OLLAMA_URL:-http://127.0.0.1:11434}"; }

step_check() {
    if ! wanted; then
        ! systemctl is-active --quiet nuxiva-cpu-engine
        return
    fi
    marker_current && same_content "$UNIT" < "$UNIT_SRC" && systemctl is-enabled --quiet nuxiva-cpu-engine && engine_ok
}

step_apply() {
    if ! wanted; then
        systemctl disable --now nuxiva-cpu-engine >/dev/null 2>&1 || true
        progress 100 "Motore CPU non necessario su questa macchina"
        return 0
    fi
    if ! marker_current; then
        progress 5 "Sorgenti del motore CPU alla revisione fissata"
        fetch_source || fail "Sorgenti del motore CPU non verificabili"
        ensure_user
        mkdir -p "$MODELS"
        if models_needed; then
            fetch_verified "$BASE_REPO" "$BASE_REVISION" "$BASE_FILE" "$BASE_SHA256" "$BASE_BYTES" "$MODELS/base.gguf" "Modello di base" 10 35 \
                || fail "Download o verifica del modello di base fallita"
            fetch_verified "$DRAFT_REPO" "$DRAFT_REVISION" "$DRAFT_FILE" "$DRAFT_SHA256" "$DRAFT_BYTES" "$MODELS/mtp-sidecar.gguf" "Modello di bozza" 45 10 \
                || fail "Download o verifica del modello di bozza fallita"
        fi
        progress 60 "Compilazione del motore CPU"
        build_engine || fail "Compilazione del motore CPU fallita"
    fi
    progress 85 "Avvio del servizio del motore CPU"
    write_env
    if write_if_changed "$UNIT" < "$UNIT_SRC"; then systemctl daemon-reload; fi
    write_marker
    systemctl enable nuxiva-cpu-engine >/dev/null 2>&1
    systemctl restart nuxiva-cpu-engine
    if ! wait_for 240 engine_ok; then
        journalctl -u nuxiva-cpu-engine -n 25 --no-pager -o cat 2>/dev/null | sed 's/^/[cpu-engine] /' || true
        start_failed
        fail "Il motore CPU non risponde (vedi le righe [cpu-engine] qui sopra)"
    fi
    rm -f "$START_FAILURES"
    progress 95 "Misura contro Ollama avviata in secondo piano"
    measure
    progress 100 "Motore CPU attivo"
}

step_main "$@"
