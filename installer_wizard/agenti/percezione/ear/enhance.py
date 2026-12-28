import logging
import os

import numpy as np

import equalizer
import native_core
from levels import utterance_gain
from tuning import tuning

try:
    from scipy.signal import lfilter
except ImportError:
    lfilter = None


def _env_f(key: str, default: float, lo: float, hi: float) -> float:
    try:
        return max(lo, min(hi, float(os.environ.get(key, default))))
    except (TypeError, ValueError):
        return default

log = logging.getLogger("nuxiva.ear")

RATE = 16000
N_FFT = 512
HOP = 128
WINDOW = np.hanning(N_FFT).astype(np.float32)
HIGHPASS_HZ = 90
OVER_SUBTRACT = 1.6
SPECTRAL_FLOOR = 0.08
TARGET_RMS = 0.075
MAX_GAIN = 18.0
PEAK = 0.97


DENOISE_FLOOR = 0.15


def _native(name: str):
    found = native_core.symbol(name)
    if found is None:
        native_core.python_fallback("ear.enhance")
    return found


class NoiseProfile:

    def __init__(self) -> None:
        self.magnitude: np.ndarray | None = None
        self.pending = np.zeros(0, dtype=np.float32)
        tracker = _native("RustNoiseTracker")
        self.native = tracker() if tracker is not None else None

    def psd(self) -> bytes | None:
        return self.native.psd() if self.native is not None else None

    def learn(self, frame: np.ndarray) -> None:
        if self.native is not None:
            self.native.learn(np.asarray(frame, dtype="<f4").tobytes())
        self.pending = np.concatenate([self.pending, frame])
        if len(self.pending) < N_FFT * 8:
            return
        spec = np.abs(_stft(self.pending)).mean(axis=0)
        self.pending = np.zeros(0, dtype=np.float32)
        self.magnitude = spec if self.magnitude is None else self.magnitude * 0.9 + spec * 0.1


def _stft(x: np.ndarray) -> np.ndarray:
    if len(x) < N_FFT:
        x = np.pad(x, (0, N_FFT - len(x)))
    count = 1 + (len(x) - N_FFT) // HOP
    idx = np.arange(N_FFT)[None, :] + HOP * np.arange(count)[:, None]
    return np.fft.rfft(x[idx] * WINDOW, axis=1)


def _istft(spec: np.ndarray, length: int) -> np.ndarray:
    frames = np.fft.irfft(spec, n=N_FFT, axis=1) * WINDOW
    out = np.zeros(HOP * (len(frames) - 1) + N_FFT, dtype=np.float32)
    norm = np.zeros_like(out)
    for i, f in enumerate(frames):
        out[i * HOP:i * HOP + N_FFT] += f
        norm[i * HOP:i * HOP + N_FFT] += WINDOW ** 2
    res = out / np.maximum(norm, 1e-6)
    if len(res) < length:
        res = np.pad(res, (0, length - len(res)))
    return res[:length]


def highpass(x: np.ndarray) -> np.ndarray:
    rc = 1.0 / (2 * np.pi * HIGHPASS_HZ)
    alpha = rc / (rc + 1.0 / RATE)
    diff = np.diff(x, prepend=x[:1])
    if lfilter:
        return lfilter([alpha], [1.0, -alpha], diff).astype(np.float32)
    y = np.empty_like(x)
    acc = 0.0
    for i, d in enumerate(diff):
        acc = alpha * (acc + d)
        y[i] = acc
    return y


def denoise(x: np.ndarray, noise: np.ndarray | None) -> np.ndarray:
    if noise is None or len(x) < N_FFT:
        return x
    spec = _stft(x)
    mag = np.abs(spec)
    gain = np.maximum(1.0 - OVER_SUBTRACT * noise[None, :] / np.maximum(mag, 1e-9), SPECTRAL_FLOOR)
    for i in range(1, len(gain)):
        gain[i] = np.maximum(gain[i], gain[i - 1] * 0.6)
    return _istft(spec * gain, len(x)).astype(np.float32)


_DF_MODEL = None
_DF_TRIED = False


import isolator


def _init_deepfilternet():
    global _DF_MODEL, _DF_TRIED
    if _DF_TRIED:
        return _DF_MODEL
    _DF_TRIED = True
    engine = os.environ.get("NUXIVA_EAR_ENHANCE_ENGINE", "auto").strip().lower()
    if engine in ("spectral", "harmochrono"):
        return None
    try:
        from df.enhance import init_df
        _DF_MODEL = init_df()
        return _DF_MODEL
    except Exception:
        _DF_MODEL = None
        return None


def deepfilter_clean(x: np.ndarray) -> np.ndarray | None:
    model = _init_deepfilternet()
    if model is None:
        return None
    try:
        import torch
        from df.enhance import enhance as df_enhance
        tensor = torch.from_numpy(x).unsqueeze(0)
        enhanced = df_enhance(model, df_state=None, audio=tensor)
        return enhanced.squeeze(0).cpu().numpy().astype(np.float32)
    except Exception:
        return None


def _floats(raw: bytes) -> np.ndarray:
    return np.frombuffer(raw, dtype="<f4").astype(np.float32)


def normalize(x: np.ndarray) -> np.ndarray:
    target = _env_f("NUXIVA_EAR_TARGET_RMS", TARGET_RMS, 0.03, 0.2)
    engine = _native("ear_normalize")
    if engine is None:
        return _py_normalize(x, target)
    return _floats(engine(np.asarray(x, dtype="<f4").tobytes(), target, float(tuning.max_gain())))


def _py_normalize(x: np.ndarray, target: float) -> np.ndarray:
    y = x * utterance_gain(x, target, tuning.max_gain())
    return (PEAK * np.tanh(y / PEAK)).astype(np.float32)


def suppress(x: np.ndarray, profile: NoiseProfile) -> np.ndarray:
    engine = _native("ear_clean_utterance")
    if engine is None:
        return denoise(highpass(x.astype(np.float32)), profile.magnitude)
    floor = _env_f("NUXIVA_EAR_DENOISE_FLOOR", DENOISE_FLOOR, 0.05, 1.0)
    return _floats(engine(np.asarray(x, dtype="<f4").tobytes(), profile.psd(), float(HIGHPASS_HZ), floor))


def harmochrono_clean(x: np.ndarray, fallback: np.ndarray) -> np.ndarray | None:
    engine = isolator.get_utterance_isolator()
    if engine is None:
        return None
    try:
        isolated = engine.process_utterance(x)
    except (IndexError, ValueError, RuntimeError) as exc:
        log.error("Isolatore vocale in errore, uso la pulizia classica: %s", exc)
        return None
    settings = isolator.IsolatorSettings.from_env()
    if settings.far_field_guard:
        guarded, _ = isolator.apply_energy_drop_guard(isolated, fallback, settings.min_retention)
        return guarded
    return isolated


def stream_frame(frame: np.ndarray, active: bool) -> np.ndarray:
    if not active:
        return frame
    engine = isolator.get_stream_isolator()
    if engine is None:
        return frame
    hop = isolator.WB_HOP
    x = np.asarray(frame, dtype=np.float32).reshape(-1)
    if x.size == 0 or x.size % hop != 0:
        return frame
    parts = [engine.step_10ms(x[i:i + hop]) for i in range(0, x.size, hop)]
    out = np.concatenate(parts)
    settings = isolator.IsolatorSettings.from_env()
    if settings.far_field_guard:
        out, _ = isolator.apply_energy_drop_guard(out, x, settings.min_retention)
    return out


def clean(x: np.ndarray, profile: NoiseProfile) -> np.ndarray:
    eq_x = equalizer.apply(x.astype(np.float32), equalizer.EqSettings.from_env())
    fallback = suppress(eq_x, profile)
    hc_out = harmochrono_clean(eq_x, fallback)
    if hc_out is not None:
        return normalize(hc_out)
    df_out = deepfilter_clean(eq_x)
    if df_out is not None:
        return normalize(df_out)
    return normalize(fallback)


def clean_pair(x: np.ndarray, profile: NoiseProfile, noise_rms: float = 0.004) -> tuple[np.ndarray, np.ndarray, str]:
    eq_x = equalizer.apply(x.astype(np.float32), equalizer.EqSettings.from_env())
    fallback = suppress(eq_x, profile)
    hc_out = harmochrono_clean(eq_x, fallback)
    if hc_out is not None:
        asr_clean = normalize(hc_out)
    else:
        df_out = deepfilter_clean(eq_x)
        asr_clean = normalize(df_out if df_out is not None else fallback)
    mode, _ = isolator.snr_probe_mode(eq_x, noise_rms)
    if mode == "dry":
        probe = normalize(highpass(eq_x))
    elif mode == "hybrid":
        probe = normalize(fallback)
    else:
        probe = asr_clean
    return asr_clean, probe, mode

