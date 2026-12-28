#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
. "$(dirname "$0")/../lib_build.sh"

NATIVE_SRC="$NUXIVA_DIR/native"
NATIVE_HOME="${NUXIVA_NATIVE_HOME:-/opt/nuxiva-native}"
RUST_VERSION="1.99.1"
MATURIN_VERSION="1.9.6"
RUSTUP_URL="https://static.rust-lang.org/rustup/dist/$(uname -m)-unknown-linux-gnu/rustup-init"
VENV="$NUXIVA_DIR/installer_wizard/venv"
EAR_VENV="${NUXIVA_EAR_HOME:-/opt/nuxiva-ear}/venv"
STAMP="$NATIVE_HOME/.installed"
EGRESS_BIN="$NATIVE_HOME/bin/nuxiva-egress"
NETGUARD_BIN="$NATIVE_HOME/bin/nuxiva-netguard"
BENCH_BIN="$NATIVE_HOME/bin/nuxiva-bench"
STUDIO_BIN="$NATIVE_HOME/bin/nuxiva-studio"
BLENDER_PLAN_BIN="$NATIVE_HOME/bin/nuxiva-blender-plan"
SITE_BIN="$NATIVE_HOME/bin/nuxiva-site"
TUTOR_BIN="$NATIVE_HOME/bin/nuxiva-tutor"
WEBAPP_BIN="$NATIVE_HOME/bin/nuxiva-webapp"
AGENDA_BIN="$NATIVE_HOME/bin/nuxiva-agenda"
SOCIAL_BIN="$NATIVE_HOME/bin/nuxiva-social"
MISSION_BIN="$NATIVE_HOME/bin/nuxiva-mission"
DNS_BIN="$NATIVE_HOME/bin/nuxiva-dns"
SCAN_BIN="$NATIVE_HOME/bin/nuxiva-scan"
CAM_DISCOVER_BIN="$NATIVE_HOME/bin/nuxiva-cam-discover"
CAM_HWSCAN_BIN="$NATIVE_HOME/bin/nuxiva-cam-hwscan"
NVRD_BIN="$NATIVE_HOME/bin/nuxiva-nvrd"
ARGO_BIN="$NATIVE_HOME/bin/nuxiva-argo"
ARGO_MODEL="$NATIVE_HOME/models/yolox_nano.onnx"
ARGO_MODEL_URL="https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_nano.onnx"
ARGO_MODEL_SHA256="c789161ed43c8269fcd4e67c67eeeb4e80c622da2eb296a20bc6007bd18a0b7d"
CAM_RULES_BIN="$NATIVE_HOME/bin/nuxiva-cam-rules"
CAM_PTZ_BIN="$NATIVE_HOME/bin/nuxiva-cam-ptz"
CAM_DETECT_BIN="$NATIVE_HOME/bin/nuxiva-cam-detect"
CAM_APPLY_BIN="$NATIVE_HOME/bin/nuxiva-cam-apply"
APP_BRIDGE_BIN="$NATIVE_HOME/bin/nuxiva-app-bridge"
AGENCY_BIN="$NATIVE_HOME/bin/nuxiva-agency"
AGENCY_UNIT_SRC="$NUXIVA_DIR/scripts/os/systemd/nuxiva-agency.service"
AGENCY_UNIT_DST=/etc/systemd/system/nuxiva-agency.service
DISPLAY_BIN="$NATIVE_HOME/bin/nuxiva-display"
DISPLAY_UNIT_SRC="$NUXIVA_DIR/scripts/os/systemd/nuxiva-display.service"
DISPLAY_UNIT_DST=/etc/systemd/system/nuxiva-display.service
SHOT_BIN="$NATIVE_HOME/bin/nuxiva-screenshot"
SHOT_UNIT_SRC="$NUXIVA_DIR/scripts/os/systemd/nuxiva-screenshot.service"
SHOT_UNIT_DST=/etc/systemd/system/nuxiva-screenshot.service
BUILD_STATE="$NUXIVA_STATE/native/build.json"
WHEEL_STATE="$NUXIVA_STATE/native/wheel.json"
BUILD_STAGE="wheel"

export RUSTUP_HOME="$NATIVE_HOME/rustup"
export CARGO_HOME="$NATIVE_HOME/cargo"
export CARGO_TARGET_DIR="$NATIVE_HOME/target"
export PATH="$CARGO_HOME/bin:$PATH"

wanted() { [ "${NUXIVA_NATIVE:-auto}" != "0" ]; }

src_hash() {
    (
        cd "$NUXIVA_DIR"
        git -c safe.directory='*' rev-parse HEAD:native 2>/dev/null | cut -c1-16
    )
}

native_loaded() { "$VENV/bin/python" -I -c "import nuxiva_native" >/dev/null 2>&1; }

step_check() {
    if ! wanted; then
        ! native_loaded && [ ! -e "$EGRESS_BIN" ]
        return
    fi
    [ -x "$VENV/bin/python" ] || return 0
    native_loaded && [ -x "$EGRESS_BIN" ] && [ -x "$NETGUARD_BIN" ] && [ -x "$DNS_BIN" ] && [ -x "$SCAN_BIN" ] && [ -x "$CAM_DISCOVER_BIN" ] && [ -x "$CAM_HWSCAN_BIN" ] && [ -x "$NVRD_BIN" ] && [ -x "$ARGO_BIN" ] && [ -x "$CAM_RULES_BIN" ] && [ -x "$CAM_PTZ_BIN" ] && [ -x "$CAM_DETECT_BIN" ] && [ -x "$BENCH_BIN" ] && [ -x "$STUDIO_BIN" ] && [ -x "$BLENDER_PLAN_BIN" ] && [ -x "$APP_BRIDGE_BIN" ] && [ -x "$AGENCY_BIN" ] && [ -x "$DISPLAY_BIN" ] && [ -x "$SHOT_BIN" ] \
        && cmp -s "$AGENCY_UNIT_SRC" "$AGENCY_UNIT_DST" && cmp -s "$DISPLAY_UNIT_SRC" "$DISPLAY_UNIT_DST" && cmp -s "$SHOT_UNIT_SRC" "$SHOT_UNIT_DST" && [ -n "$(src_hash)" ] && [ "$(cat "$STAMP" 2>/dev/null)" = "$(src_hash)" ]
}

agency_env() {
    local vram=0
    if command -v nvidia-smi >/dev/null 2>&1; then
        vram=$(nvidia-smi --query-gpu=memory.total --format=csv,noheader,nounits 2>/dev/null | sort -n | tail -n 1 | tr -dc '0-9')
    fi
    install -d -m 0755 /etc/nuxiva
    printf '%s\n' '# Gestito da Nuxiva OS: memoria della scheda video rilevata in MB' "NUXIVA_AGENCY_VRAM_MB=${vram:-0}" \
        > /etc/nuxiva/agency.env
    chmod 0644 /etc/nuxiva/agency.env
}

install_rust() {
    rustc --version 2>/dev/null | grep -q " $RUST_VERSION " && return 0
    local tmp rc=1
    tmp=$(mktemp -d)
    if curl --proto '=https' --tlsv1.2 -fsSL "$RUSTUP_URL" -o "$tmp/rustup-init" \
        && curl --proto '=https' --tlsv1.2 -fsSL "$RUSTUP_URL.sha256" -o "$tmp/rustup-init.sha256" \
        && [ "$(cut -d' ' -f1 "$tmp/rustup-init.sha256")" = "$(sha256sum "$tmp/rustup-init" | cut -d' ' -f1)" ]; then
        chmod 700 "$tmp/rustup-init"
        "$tmp/rustup-init" -y -q --no-modify-path --profile minimal --default-toolchain "$RUST_VERSION" && rc=0
    fi
    rm -rf "$tmp"
    return "$rc"
}

build_state() {
    local dir tmp
    dir=$(dirname "$BUILD_STATE")
    install -d -m 0755 "$dir" || return 0
    tmp=$(mktemp "$dir/.build.XXXXXX") || return 0
    printf '{"state":"%s","stage":"%s","at":%s,"rev":"%s"}\n' "$1" "$2" "$(date +%s)" "$(src_hash)" > "$tmp"
    chmod 0644 "$tmp"
    mv -f "$tmp" "$BUILD_STATE"
}

stage() {
    BUILD_STAGE="$1"
    build_state "${2:-building}" "$1"
}

wheel_state() {
    local dir tmp
    dir=$(dirname "$WHEEL_STATE")
    install -d -m 0755 "$dir" || return 0
    tmp=$(mktemp "$dir/.wheel.XXXXXX") || return 0
    printf '{"rev":"%s","at":%s}\n' "$(src_hash)" "$(date +%s)" > "$tmp"
    chmod 0644 "$tmp"
    mv -f "$tmp" "$WHEEL_STATE"
}

install_ear_wheel() {
    [ -x "$EAR_VENV/bin/pip" ] || return 0
    if "$EAR_VENV/bin/pip" install -q --force-reinstall --no-deps "$NATIVE_HOME"/wheels/nuxiva_native-*.whl \
        && "$EAR_VENV/bin/python" -I -c "import nuxiva_native" >/dev/null 2>&1; then
        rm -f "${EAR_VENV%/venv}/.native-unsupported"
        systemctl try-restart nuxiva-ear >/dev/null 2>&1 || true
        info "Modulo nativo installato anche nell'ascolto vocale"
    else
        warn "Modulo nativo non installato nell'ascolto vocale: resta il motore Python"
    fi
}

on_exit() {
    local rc=$?
    [ "$rc" -eq 0 ] || build_state failed "$BUILD_STAGE"
}

install_wheel() {
    progress 74 "Installazione del modulo nativo nel supervisore"
    "$VENV/bin/pip" install -q --force-reinstall --no-deps "$NATIVE_HOME"/wheels/nuxiva_native-*.whl \
        || fail "Installazione del modulo nativo non riuscita"
    native_loaded || fail "Il modulo nativo non si carica"
    install_ear_wheel
    wheel_state
    build_state ready wheel
    info "Modulo nativo installato: il supervisore lo ricarica da solo appena finiscono i passi in corso"
}

step_apply() {
    if ! wanted; then
        build_state disabled done
        progress 50 "Core nativo disattivato: ritorno al motore Python"
        "$VENV/bin/pip" uninstall -y -q nuxiva-native >/dev/null 2>&1 || true
        [ -x "$EAR_VENV/bin/pip" ] && "$EAR_VENV/bin/pip" uninstall -y -q nuxiva-native >/dev/null 2>&1 || true
        systemctl disable --now nuxiva-agency >/dev/null 2>&1 || true
        systemctl disable --now nuxiva-display >/dev/null 2>&1 || true
        systemctl disable --now nuxiva-screenshot >/dev/null 2>&1 || true
        rm -f "$STAMP" "$WHEEL_STATE" "$EGRESS_BIN" "$NETGUARD_BIN" "$BENCH_BIN" "$STUDIO_BIN" "$BLENDER_PLAN_BIN" "$APP_BRIDGE_BIN" "$AGENCY_BIN" "$AGENCY_UNIT_DST" "$DISPLAY_BIN" "$DISPLAY_UNIT_DST" "$SHOT_BIN" "$SHOT_UNIT_DST"
        progress 100 "Core nativo disattivato"
        return 0
    fi
    [ -x "$VENV/bin/python" ] || { progress 100 "Ambiente del supervisore non pronto: nuovo tentativo al prossimo avvio"; return 0; }
    [ -f "$NATIVE_SRC/Cargo.lock" ] || fail "Sorgenti del core nativo assenti"
    install -d -m 0755 "$NATIVE_HOME"
    trap on_exit EXIT
    stage wheel

    progress 5 "Installazione compilatore C (build-essential)"
    apt_install build-essential

    progress 10 "Toolchain Rust $RUST_VERSION verificata (checksum SHA-256)"
    retry 3 5 install_rust || fail "Installazione della toolchain Rust non riuscita"

    progress 35 "Preparazione dello strumento di build"
    [ -x "$NATIVE_HOME/build/bin/maturin" ] || python3 -m venv "$NATIVE_HOME/build"
    retry 3 5 "$NATIVE_HOME/build/bin/pip" install -q "maturin==$MATURIN_VERSION" || fail "Installazione di maturin non riuscita"

    rm -rf "$NATIVE_HOME/wheels"
    (
        cd "$NATIVE_SRC/crates/nuxiva-native"
        cargo_stream "Compilazione del message broker in Rust" 50 74 nuxiva-native \
            "$NATIVE_HOME/build/bin/maturin" build --profile "$BUILD_PROFILE" --locked --out "$NATIVE_HOME/wheels"
    ) || fail "Compilazione del core nativo non riuscita"
    install_wheel

    BUILD_STAGE=egress
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del proxy di uscita della sandbox" 75 79 nuxiva-egress cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-egress
    ) || fail "Compilazione del proxy di uscita non riuscita"
    install -d -m 0755 -o root -g root "$NATIVE_HOME/bin"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-egress" "$EGRESS_BIN.new"
    mv -f "$EGRESS_BIN.new" "$EGRESS_BIN"

    BUILD_STAGE=netguard
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del motore di analisi del traffico (firewall)" 80 81 nuxiva-netguard cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-netguard
    ) || fail "Compilazione del motore di analisi del traffico non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-netguard" "$NETGUARD_BIN.new"
    mv -f "$NETGUARD_BIN.new" "$NETGUARD_BIN"

    BUILD_STAGE=bench
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del banco di misura di latenza e precisione" 81 81 nuxiva-bench cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-bench-core --bin nuxiva-bench
    ) || fail "Compilazione del banco di misura non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-bench" "$BENCH_BIN.new"
    mv -f "$BENCH_BIN.new" "$BENCH_BIN"

    BUILD_STAGE=studio
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del ponte verso i motori generativi locali" 81 81 nuxiva-studio cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-local-studio --bin nuxiva-studio
    ) || fail "Compilazione del ponte verso i motori generativi non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-studio" "$STUDIO_BIN.new"
    mv -f "$STUDIO_BIN.new" "$STUDIO_BIN"

    BUILD_STAGE=blender-plan
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del validatore delle scene 3D" 81 81 nuxiva-blender-plan cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-blender-bridge --bin nuxiva-blender-plan
    ) || fail "Compilazione del validatore delle scene 3D non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-blender-plan" "$BLENDER_PLAN_BIN.new"
    mv -f "$BLENDER_PLAN_BIN.new" "$BLENDER_PLAN_BIN"

    BUILD_STAGE=site
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del costruttore di siti statici" 81 81 nuxiva-site cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-site-forge --bin nuxiva-site
    ) || fail "Compilazione del costruttore di siti non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-site" "$SITE_BIN.new"
    mv -f "$SITE_BIN.new" "$SITE_BIN"

    BUILD_STAGE=tutor
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del docente con ripetizione dilazionata" 81 81 nuxiva-tutor cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-tutor-core --bin nuxiva-tutor
    ) || fail "Compilazione del docente non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-tutor" "$TUTOR_BIN.new"
    mv -f "$TUTOR_BIN.new" "$TUTOR_BIN"

    BUILD_STAGE=webapp
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del generatore di applicazioni web" 81 81 nuxiva-webapp cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-web-forge --bin nuxiva-webapp
    ) || fail "Compilazione del generatore di applicazioni web non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-webapp" "$WEBAPP_BIN.new"
    mv -f "$WEBAPP_BIN.new" "$WEBAPP_BIN"

    BUILD_STAGE=agenda
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del motore dell'agenda" 81 81 nuxiva-agenda cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-agenda-core --bin nuxiva-agenda
    ) || fail "Compilazione del motore dell'agenda non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-agenda" "$AGENDA_BIN.new"
    mv -f "$AGENDA_BIN.new" "$AGENDA_BIN"

    BUILD_STAGE=social
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del motore social" 81 81 nuxiva-social cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-social-core --bin nuxiva-social
    ) || fail "Compilazione del motore social non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-social" "$SOCIAL_BIN.new"
    mv -f "$SOCIAL_BIN.new" "$SOCIAL_BIN"

    BUILD_STAGE=mission
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del motore delle missioni lunghe" 81 81 nuxiva-mission cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-mission-ledger --bin nuxiva-mission
    ) || fail "Compilazione del motore delle missioni lunghe non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-mission" "$MISSION_BIN.new"
    mv -f "$MISSION_BIN.new" "$MISSION_BIN"

    BUILD_STAGE=dns
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del filtro DNS" 81 81 nuxiva-dns cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-dns-shield --bin nuxiva-dns
    ) || fail "Compilazione del filtro DNS non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-dns" "$DNS_BIN.new"
    mv -f "$DNS_BIN.new" "$DNS_BIN"

    BUILD_STAGE=scan
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione dell'analisi dei contenuti" 81 81 nuxiva-scan cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-content-shield --bin nuxiva-scan
    ) || fail "Compilazione dell'analisi dei contenuti non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-scan" "$SCAN_BIN.new"
    mv -f "$SCAN_BIN.new" "$SCAN_BIN"

    BUILD_STAGE=cam-discover
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione della ricerca guidata delle telecamere" 81 81 nuxiva-cam-discover cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-cam-discover --bin nuxiva-cam-discover --bin nuxiva-cam-apply
    ) || fail "Compilazione della ricerca guidata delle telecamere non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-cam-discover" "$CAM_DISCOVER_BIN.new"
    mv -f "$CAM_DISCOVER_BIN.new" "$CAM_DISCOVER_BIN"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-cam-apply" "$CAM_APPLY_BIN.new"
    mv -f "$CAM_APPLY_BIN.new" "$CAM_APPLY_BIN"

    BUILD_STAGE=cam-engine
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del motore di registrazione delle telecamere" 81 81 nuxiva-nvrd cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-cam-hwscan --bin nuxiva-cam-hwscan -p nuxiva-cam-record --bin nuxiva-nvrd -p nuxiva-cam-rules --bin nuxiva-cam-rules -p nuxiva-cam-ptz --bin nuxiva-cam-ptz -p nuxiva-cam-detect --bin nuxiva-cam-detect -p nuxiva-nvr-argo --bin nuxiva-argo
    ) || fail "Compilazione del motore di registrazione delle telecamere non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-cam-hwscan" "$CAM_HWSCAN_BIN.new"
    mv -f "$CAM_HWSCAN_BIN.new" "$CAM_HWSCAN_BIN"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-nvrd" "$NVRD_BIN.new"
    mv -f "$NVRD_BIN.new" "$NVRD_BIN"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-argo" "$ARGO_BIN.new"
    mv -f "$ARGO_BIN.new" "$ARGO_BIN"
    if [ ! -f "$ARGO_MODEL" ] || ! echo "$ARGO_MODEL_SHA256  $ARGO_MODEL" | sha256sum -c --status - 2>/dev/null; then
        install -d -m 0755 -o root -g root "$NATIVE_HOME/models"
        if curl -fsSL --max-time 120 -o "$ARGO_MODEL.new" "$ARGO_MODEL_URL" && echo "$ARGO_MODEL_SHA256  $ARGO_MODEL.new" | sha256sum -c --status -; then
            chmod 0644 "$ARGO_MODEL.new"
            mv -f "$ARGO_MODEL.new" "$ARGO_MODEL"
        else
            rm -f "$ARGO_MODEL.new"
            warn "Modello di riconoscimento oggetti non scaricato: l'NVR usera solo il rilevamento del movimento"
        fi
    fi
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-cam-rules" "$CAM_RULES_BIN.new"
    mv -f "$CAM_RULES_BIN.new" "$CAM_RULES_BIN"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-cam-ptz" "$CAM_PTZ_BIN.new"
    mv -f "$CAM_PTZ_BIN.new" "$CAM_PTZ_BIN"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-cam-detect" "$CAM_DETECT_BIN.new"
    mv -f "$CAM_DETECT_BIN.new" "$CAM_DETECT_BIN"

    BUILD_STAGE=app-bridge
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione dei connettori verso i programmi professionali" 81 81 nuxiva-app-bridge cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-app-bridge --bin nuxiva-app-bridge
    ) || fail "Compilazione dei connettori verso i programmi professionali non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-app-bridge" "$APP_BRIDGE_BIN.new"
    mv -f "$APP_BRIDGE_BIN.new" "$APP_BRIDGE_BIN"

    BUILD_STAGE=agency
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del motore multi-agente dei progetti" 82 82 nuxiva-agency cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-agency
    ) || fail "Compilazione del motore multi-agente non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-agency" "$AGENCY_BIN.new"
    mv -f "$AGENCY_BIN.new" "$AGENCY_BIN"
    install -m 0644 -o root -g root "$AGENCY_UNIT_SRC" "$AGENCY_UNIT_DST"
    agency_env
    systemctl daemon-reload
    systemctl enable nuxiva-agency >/dev/null 2>&1 || true
    systemctl restart nuxiva-agency || fail "Avvio del motore multi-agente non riuscito"

    BUILD_STAGE=display
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del gestore dei widget della pagina 80" 83 84 nuxiva-display cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-display
    ) || fail "Compilazione del gestore dei widget non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-display" "$DISPLAY_BIN.new"
    mv -f "$DISPLAY_BIN.new" "$DISPLAY_BIN"
    install -m 0644 -o root -g root "$DISPLAY_UNIT_SRC" "$DISPLAY_UNIT_DST"
    systemctl daemon-reload
    systemctl enable nuxiva-display >/dev/null 2>&1 || true
    systemctl restart nuxiva-display || fail "Avvio del gestore dei widget non riuscito"

    BUILD_STAGE=screenshot
    (
        cd "$NATIVE_SRC"
        cargo_stream "Compilazione del servizio screenshot con il tasto Stamp" 85 85 nuxiva-screenshot cargo build --profile "$BUILD_PROFILE" --locked -p nuxiva-screenshot
    ) || fail "Compilazione del servizio screenshot non riuscita"
    install -m 0755 -o root -g root "$CARGO_TARGET_DIR/$BUILD_PROFILE/nuxiva-screenshot" "$SHOT_BIN.new"
    mv -f "$SHOT_BIN.new" "$SHOT_BIN"
    install -m 0644 -o root -g root "$SHOT_UNIT_SRC" "$SHOT_UNIT_DST"
    systemctl daemon-reload
    systemctl enable nuxiva-screenshot >/dev/null 2>&1 || true
    systemctl restart nuxiva-screenshot || fail "Avvio del servizio screenshot non riuscito"

    src_hash > "$STAMP"
    build_state ready done
    progress 100 "Core nativo Rust pronto"
}

step_main "$@"
