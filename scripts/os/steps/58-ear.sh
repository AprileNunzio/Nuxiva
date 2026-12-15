#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"

EAR=/opt/nuxiva-ear
UNIT_SRC="$NUXIVA_DIR/scripts/os/systemd/nuxiva-ear.service"
UNIT=/etc/systemd/system/nuxiva-ear.service
EDIR="$NUXIVA_DIR/installer_wizard/agenti/percezione/ear"
CODE=("$EDIR/service.py" "$EDIR/broadcast.py" "$EDIR/stt.py" "$EDIR/words.py" "$EDIR/learner.py" "$EDIR/enhance.py" "$EDIR/isolator.py" "$EDIR/idiolect.py" "$EDIR/music.py" "$EDIR/music_room.py"
      "$EDIR/wakeword.py" "$EDIR/wake_template.py" "$EDIR/voiceprint.py" "$EDIR/earconf.py" "$EDIR/tuning.py" "$EDIR/autolevel.py" "$EDIR/levels.py" "$EDIR/equalizer.py"
      "$EDIR/vocabulary.py" "$EDIR/online_stt.py" "$EDIR/langpick.py"
      "$EDIR/recorder.py" "$EDIR/reviewer.py" "$EDIR/deep_review.py" "$EDIR/review_metrics.py" "$EDIR/journal.py" "$EDIR/capture.py"
      "$EDIR/feedback.py" "$EDIR/livecap.py" "$EDIR/livegov.py" "$EDIR/keepalive.py" "$EDIR/link_state.py" "$EDIR/host_mic.py"
      "$EDIR/ingress.py" "$EDIR/endpoint.py" "$EDIR/enrollment.py" "$EDIR/enrollment_script.py" "$EDIR/enterprise.py" "$EDIR/ambient_events.py" "$EDIR/audio_bus.py" "$EDIR/live_sound.py" "$EDIR/stem_masks.py" "$EDIR/echo_canceller.py" "$EDIR/spatial.py" "$EDIR/acoustic_backbone.py" "$EDIR/acoustic_baseline.py" "$EDIR/neural_separator.py" "$EDIR/av_fusion.py" "$EDIR/playback_monitor.py" "$EDIR/synapse_engine.py" "$EDIR/mic_array.py" "$EDIR/array_capture.py" "$EDIR/vote.py" "$EDIR/consensus.py" "$EDIR/duplex.py" "$EDIR/duplex_link.py" "$EDIR/barge_gate.py" "$EDIR/window_gate.py" "$EDIR/speech_stream.py" "$EDIR/barge.py" "$EDIR/merge.py" "$EDIR/intents.json" "$EDIR/backchannel.json" "$EDIR/nvr_scribe.py" "$EDIR/scribe_spool.py" "$EDIR/conditioner.py" "$EDIR/scene.py" "$EDIR/speakers.py" "$EDIR/attribution.py" "$EDIR/attest_mixin.py" "$EDIR/danger.py" "$EDIR/distress.py" "$EDIR/distress_rules.py" "$NUXIVA_DIR/installer_wizard/agenti/percezione/biometrics/embeddings.py"
      "$NUXIVA_DIR/installer_wizard/agenti/percezione/biometrics/sealed_rows.py" "$NUXIVA_DIR/installer_wizard/backend/native_core.py")
OWW_URL=https://github.com/dscripka/openWakeWord/releases/download/v0.5.1
OWW_FILES=(melspectrogram.onnx embedding_model.onnx)
WAKE_NAME="${NUXIVA_WAKEWORD_MODEL:-ehi_nuxiva}"
[[ "$WAKE_NAME" =~ ^[A-Za-z0-9][A-Za-z0-9_.-]{0,63}$ && "$WAKE_NAME" != *..* ]] || WAKE_NAME=ehi_nuxiva
WAKE_FILE="$EAR/wakeword/$WAKE_NAME.onnx"
SPEAKER_URL=https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/wespeaker_en_voxceleb_resnet34_LM.onnx
SHERPA_VERSION=1.13.8
ISOLATOR_BASE_URL=https://huggingface.co/VoVanPhuc/HarmoChrono/resolve/main
NATIVE_WHEELS="${NUXIVA_NATIVE_HOME:-/opt/nuxiva-native}/wheels"

stt_model() {
    if [ -n "${NUXIVA_STT_MODEL:-}" ]; then echo "$NUXIVA_STT_MODEL"
    elif [ "$(nproc)" -ge 6 ] && grep -q avx2 /proc/cpuinfo; then echo small
    else echo base
    fi
}

wake_model() {
    if [ -n "${NUXIVA_WAKE_MODEL:-}" ]; then echo "$NUXIVA_WAKE_MODEL"
    elif [ "$(nproc)" -ge 6 ] && grep -q avx2 /proc/cpuinfo; then echo base
    else echo tiny
    fi
}

review_model() {
    case "${NUXIVA_EAR_REVIEW_MODEL:-same}" in
        base|small|medium) echo "${NUXIVA_EAR_REVIEW_MODEL}" ;;
        *) echo "" ;;
    esac
}

ear_enabled() { [ "${NUXIVA_EAR:-1}" != "0" ]; }
ear_ok() { timeout 3 bash -c 'exec 3<>/dev/tcp/127.0.0.1/8093' 2>/dev/null; }
py() { "$EAR/venv/bin/python" "$@"; }
cipher_ready() { [ -e "$EAR/.cipher-unsupported" ] || py -c "import cryptography" 2>/dev/null; }

model_cached() {
    local m
    for m in "$(stt_model)" "$(wake_model)" "$(review_model)"; do
        [ -z "$m" ] && continue
        [ -n "$(find "$EAR/models" -maxdepth 1 -type d -name "*faster-whisper-$m" 2>/dev/null)" ] || return 1
    done
}

wake_wanted() {
    case "${NUXIVA_WAKEWORD:-auto}" in
        0) return 1 ;;
        1) return 0 ;;
        *) ! commercial ;;
    esac
}

instant_ready() {
    local f
    wake_wanted || return 0
    [ -e "$EAR/.instant-unsupported" ] && return 0
    [ -s "$WAKE_FILE" ] || [ -n "${NUXIVA_WAKEWORD_URL:-}" ] || return 0
    py -c "import openwakeword" 2>/dev/null || return 1
    [ -s "$WAKE_FILE" ] || return 1
    for f in "${OWW_FILES[@]}"; do [ -s "$EAR/wakeword/$f" ] || return 1; done
}

fetch_wake_model() {
    local url="${NUXIVA_WAKEWORD_URL:-}" sum="${NUXIVA_WAKEWORD_SHA256:-}"
    [ -s "$WAKE_FILE" ] && return 0
    [ -n "$url" ] || return 1
    [[ "$url" == https://* ]] || { warn "NUXIVA_WAKEWORD_URL deve usare https://"; return 1; }
    [[ "${sum,,}" =~ ^[0-9a-f]{64}$ ]] || { warn "NUXIVA_WAKEWORD_SHA256 mancante o non valida: modello «Ehi, Nuxiva» non scaricato"; return 1; }
    retry 3 5 curl -fsSL --proto =https --tlsv1.2 --max-filesize 20000000 -o "$WAKE_FILE.part" "$url" || { rm -f "$WAKE_FILE.part"; return 1; }
    if ! echo "${sum,,}  $WAKE_FILE.part" | sha256sum -c --status; then
        rm -f "$WAKE_FILE.part"
        warn "Il modello «Ehi, Nuxiva» scaricato non corrisponde a NUXIVA_WAKEWORD_SHA256: scartato"
        return 1
    fi
    chmod 0644 "$WAKE_FILE.part"
    mv -f "$WAKE_FILE.part" "$WAKE_FILE"
}

native_wanted() {
    [ "${NUXIVA_NATIVE:-auto}" != "0" ] && compgen -G "$NATIVE_WHEELS/nuxiva_native-*.whl" >/dev/null
}

native_ready() {
    native_wanted || return 0
    [ -e "$EAR/.native-unsupported" ] && return 0
    py -I -c "import nuxiva_native; nuxiva_native.RustDenoiser" 2>/dev/null
}

install_native() {
    "$EAR/venv/bin/pip" install -q --force-reinstall --no-deps "$NATIVE_WHEELS"/nuxiva_native-*.whl && native_ready
}

voiceprint_ready() {
    [ "${NUXIVA_VOICEPRINT:-1}" = "0" ] && return 0
    [ -e "$EAR/.voiceprint-unsupported" ] && return 0
    py -c "import sherpa_onnx" 2>/dev/null && [ -s "$EAR/voiceprint/speaker.onnx" ]
}

install_instant() {
    local f
    mkdir -p "$EAR/wakeword"
    if ! py -c "import openwakeword" 2>/dev/null; then
        retry 3 5 "$EAR/venv/bin/pip" install -q onnxruntime requests tqdm scipy \
            && retry 3 5 "$EAR/venv/bin/pip" install -q --no-deps openwakeword || return 1
    fi
    local oww_i=0
    for f in "${OWW_FILES[@]}"; do
        oww_i=$((oww_i + 1))
        [ -s "$EAR/wakeword/$f" ] && continue
        retry 3 5 download_file "$EAR/wakeword/$f" "$OWW_URL/$f" "Wakeword ($f)" $((55 + oww_i * 5)) 5 || return 1
    done
    fetch_wake_model || return 1
    py -c "
from openwakeword.model import Model
Model(wakeword_models=['$WAKE_FILE'], inference_framework='onnx',
      melspec_model_path='$EAR/wakeword/melspectrogram.onnx', embedding_model_path='$EAR/wakeword/embedding_model.onnx')"
}

install_voiceprint() {
    mkdir -p "$EAR/voiceprint"
    if ! py -c "import sherpa_onnx" 2>/dev/null; then
        retry 3 5 "$EAR/venv/bin/pip" install -q "sherpa-onnx==$SHERPA_VERSION" "sherpa-onnx-core==$SHERPA_VERSION" || return 1
    fi
    if [ ! -s "$EAR/voiceprint/speaker.onnx" ]; then
        retry 3 10 download_file "$EAR/voiceprint/speaker.onnx" "$SPEAKER_URL" "speaker.onnx" 75 10 || return 1
    fi
    py -c "
import sherpa_onnx
sherpa_onnx.SpeakerEmbeddingExtractor(sherpa_onnx.SpeakerEmbeddingExtractorConfig(model='$EAR/voiceprint/speaker.onnx'))"
}

isolator_preset() {
    case "${NUXIVA_EAR_ISOLATOR_PRESET:-auto}" in
        base_16k|pro_16k) echo "${NUXIVA_EAR_ISOLATOR_PRESET}" ;;
        *)
            if [ "$(nproc)" -ge 6 ] && grep -q avx2 /proc/cpuinfo; then echo pro_16k
            else echo base_16k
            fi
            ;;
    esac
}

isolator_wanted() {
    case "${NUXIVA_EAR_ISOLATOR:-auto}" in
        0) return 1 ;;
        1) return 0 ;;
        *) ! commercial ;;
    esac
}

isolator_ready() {
    isolator_wanted || return 0
    [ -e "$EAR/.isolator-unsupported" ] && return 0
    local preset
    preset=$(isolator_preset)
    [ -n "${NUXIVA_EAR_ISOLATOR_MODEL:-}" ] && [ -s "$NUXIVA_EAR_ISOLATOR_MODEL" ] && return 0
    py -c "import onnxruntime" 2>/dev/null && [ -s "$EAR/isolator/research/$preset/model_int8.onnx" ]
}

install_isolator() {
    local preset dest url sum
    preset=$(isolator_preset)
    dest="$EAR/isolator/research/$preset/model_int8.onnx"
    url="${NUXIVA_EAR_ISOLATOR_URL:-$ISOLATOR_BASE_URL/$preset/model_int8.onnx}"
    sum="${NUXIVA_EAR_ISOLATOR_SHA256:-}"
    [[ "$url" == https://* ]] || { warn "NUXIVA_EAR_ISOLATOR_URL deve usare https://"; return 1; }
    mkdir -p "$(dirname "$dest")"
    if ! py -c "import onnxruntime" 2>/dev/null; then
        retry 3 5 "$EAR/venv/bin/pip" install -q onnxruntime || return 1
    fi
    if [ ! -s "$dest" ]; then
        retry 3 10 curl -fsSL --proto =https --tlsv1.2 --max-filesize 60000000 -o "$dest.part" "$url" || { rm -f "$dest.part"; return 1; }
        if [ -n "$sum" ]; then
            if [[ ! "${sum,,}" =~ ^[0-9a-f]{64}$ ]] || ! echo "${sum,,}  $dest.part" | sha256sum -c --status; then
                rm -f "$dest.part"
                warn "Checksum SHA-256 non valido per il modello HarmoChrono: scartato"
                return 1
            fi
        fi
        chmod 0644 "$dest.part"
        mv -f "$dest.part" "$dest"
    fi
    py -c "import onnxruntime as ort; ort.InferenceSession('$dest', providers=['CPUExecutionProvider'])"
}

step_check() {
    if ! ear_enabled; then
        ! systemctl is-active --quiet nuxiva-ear
        return
    fi
    py -c "import faster_whisper, websockets" 2>/dev/null || return 1
    cipher_ready || return 1
    model_cached && instant_ready && voiceprint_ready && isolator_ready && native_ready || return 1
    same_content "$UNIT" < "$UNIT_SRC" && systemctl is-enabled --quiet nuxiva-ear && ear_ok \
        && code_current ear "${CODE[@]}"
}

step_apply() {
    if ! ear_enabled; then
        systemctl disable --now nuxiva-ear >/dev/null 2>&1 || true
        progress 100 "Ascolto vocale disabilitato da configurazione"
        return 0
    fi
    mkdir -p "$EAR/models"
    progress 10 "Ambiente di riconoscimento vocale"
    [ -x "$EAR/venv/bin/python" ] || python3 -m venv "$EAR/venv"
    if ! py -c "import faster_whisper, websockets" 2>/dev/null; then
        retry 3 5 "$EAR/venv/bin/pip" install -q --upgrade pip
        retry 3 5 "$EAR/venv/bin/pip" install -q faster-whisper websockets
    fi
    if ! cipher_ready; then
        if retry 2 5 "$EAR/venv/bin/pip" install -q cryptography; then rm -f "$EAR/.cipher-unsupported"
        else warn "Libreria di cifratura non installata: il registro dell'ascolto resta spento, l'ascolto funziona"
            touch "$EAR/.cipher-unsupported"
        fi
    fi

    local model
    model=$(stt_model)
    if ! model_cached; then
        progress 35 "Download del modello di ascolto ($model)"
        retry 3 10 py -c "
from faster_whisper import WhisperModel
for m in {x for x in ('$model', '$(wake_model)', '$(review_model)') if x}:
    WhisperModel(m, device='cpu', compute_type='int8', download_root='$EAR/models')
print('modelli pronti')"
    else
        progress 35 "Modello di ascolto ($model) già presente"
    fi

    progress 55 "Rilevatore istantaneo «Ehi, Nuxiva»"
    if commercial; then
        if wake_wanted; then
            warn "I modelli di base di openWakeWord hanno licenza CC BY-NC-SA 4.0 (non commerciale): li installo perché NUXIVA_WAKEWORD=1"
        else
            info "Uso commerciale: i modelli di base di openWakeWord (CC BY-NC-SA 4.0) non si installano da soli; NUXIVA_WAKEWORD=1 per installarli comunque"
        fi
    fi
    if wake_wanted && [ ! -s "$WAKE_FILE" ] && [ -z "${NUXIVA_WAKEWORD_URL:-}" ]; then
        info "Modello «Ehi, Nuxiva» non presente in $WAKE_FILE: l'attivazione usa il riconoscimento del parlato"
    elif wake_wanted && ! instant_ready; then
        if install_instant; then rm -f "$EAR/.instant-unsupported"
        else warn "Rilevatore istantaneo non supportato da questo hardware: resta l'attivazione con il parlato"
            touch "$EAR/.instant-unsupported"
        fi
    fi

    progress 70 "Riconoscimento della persona dalla voce"
    if [ "${NUXIVA_VOICEPRINT:-1}" != "0" ] && ! voiceprint_ready; then
        if install_voiceprint; then rm -f "$EAR/.voiceprint-unsupported"
        else warn "Impronta vocale non supportata da questo hardware: Nuxiva riconoscerà le persone solo dal volto"
            touch "$EAR/.voiceprint-unsupported"
        fi
    fi
    if ! native_ready; then
        if install_native; then rm -f "$EAR/.native-unsupported"
        else warn "Pulizia del suono in Rust non disponibile: l'ascolto usa il motore Python"
            touch "$EAR/.native-unsupported"
        fi
    fi
    progress 80 "Isolatore vocale neurale HarmoChrono"
    if commercial; then
        if isolator_wanted; then
            warn "I pesi di ricerca HarmoChrono hanno licenza CC BY-NC-SA 4.0 (non commerciale): usa NUXIVA_EAR_ISOLATOR_MODEL per pesi commerciali Apache 2.0"
        else
            info "Uso commerciale: i pesi di ricerca HarmoChrono (CC BY-NC-SA 4.0) non si installano da soli; imposta NUXIVA_EAR_ISOLATOR_MODEL per pesi commerciali"
        fi
    fi
    if isolator_wanted && ! isolator_ready; then
        if install_isolator; then rm -f "$EAR/.isolator-unsupported"
        else warn "Isolatore vocale HarmoChrono non disponibile su questo hardware: resta il denoiser nativo Rust"
            touch "$EAR/.isolator-unsupported"
        fi
    fi
    mkdir -p /var/lib/nuxiva/voiceprints
    chmod 700 /var/lib/nuxiva/voiceprints

    progress 85 "Avvio del servizio di ascolto"
    local k_user="${NUXIVA_KIOSK_USER:-nuxiva-kiosk}"
    if id "$k_user" >/dev/null 2>&1 && command -v loginctl >/dev/null 2>&1; then
        loginctl enable-linger "$k_user" >/dev/null 2>&1 || true
        local k_uid
        k_uid=$(id -u "$k_user" 2>/dev/null || echo 1001)
        systemctl start "user@${k_uid}.service" >/dev/null 2>&1 || true
    fi
    if write_if_changed "$UNIT" < "$UNIT_SRC"; then systemctl daemon-reload; fi
    systemctl enable nuxiva-ear >/dev/null 2>&1
    systemctl restart nuxiva-ear
    if ! wait_for 180 ear_ok; then
        journalctl -u nuxiva-ear -n 25 --no-pager -o cat 2>/dev/null | sed 's/^/[ear] /' || true
        fail "Il servizio di ascolto non risponde (vedi le righe [ear] qui sopra)"
    fi
    code_mark ear "${CODE[@]}"
    info "Ascolto vocale attivo (modello $model): dì \"Nuxiva\" o \"Ehi, Nuxiva\" seguito dalla richiesta"
    progress 100 "Ascolto vocale attivo"
}

step_main "$@"
