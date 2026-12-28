from __future__ import annotations

import hashlib
import logging
import math
import os
import threading
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

import native_core

try:
    import earconf
except ImportError:
    from agenti.percezione.ear import earconf

log = logging.getLogger("nuxiva.ear.isolator")

WB_RATE = 16_000
WB_N_FFT = 640
WB_HOP = 160
WB_BINS = WB_N_FFT // 2 + 1
WB_PAD_LEFT = WB_N_FFT - WB_HOP
WB_DEFAULT_LOOKAHEAD = 2
WB_FLUSH_FRAMES = 3
MAX_ONNX_BYTES = 256 * 1024 * 1024

DEFAULT_ROOT = Path(os.environ.get("NUXIVA_EAR_ISOLATOR_DIR", "/opt/nuxiva-ear/isolator"))
RESEARCH_SUBDIR = "research"


def _is_commercial() -> bool:
    return os.environ.get("NUXIVA_COMMERCIAL", "0").strip().lower() in ("1", "true", "yes", "on")


def _has_avx2() -> bool:
    try:
        return "avx2" in Path("/proc/cpuinfo").read_text(encoding="utf-8")
    except OSError:
        return True


def _default_preset() -> str:
    cpus = os.cpu_count() or 4
    return "pro_16k" if cpus >= 6 and _has_avx2() else "base_16k"


@dataclass(frozen=True, slots=True)
class IsolatorSettings:
    engine: str
    preset: str
    suppression_level: float
    attenuation_limit_db: float | None
    far_field_guard: bool
    min_retention: float
    stream_enabled: bool
    threads: int
    model_override: str
    expected_sha256: str

    @classmethod
    def from_env(cls) -> "IsolatorSettings":
        engine = os.environ.get("NUXIVA_EAR_ENHANCE_ENGINE", "auto").strip().lower()
        if engine not in ("auto", "harmochrono", "deepfilternet", "spectral"):
            engine = "auto"
        preset = os.environ.get("NUXIVA_EAR_ISOLATOR_PRESET", "auto").strip().lower()
        if preset not in ("auto", "base_16k", "pro_16k"):
            preset = "auto"
        if preset == "auto":
            preset = _default_preset()
        suppression = earconf.number("NUXIVA_EAR_SUPPRESSION", 100.0, 0.0, 100.0)
        raw_cap = earconf.number("NUXIVA_EAR_ATTENUATION_LIMIT_DB", 18.0, 0.0, 60.0)
        attenuation_cap = None if raw_cap <= 0.0 else raw_cap
        far_field = earconf.flag("NUXIVA_EAR_FAR_FIELD_GUARD", True)
        min_ret = earconf.number("NUXIVA_EAR_MIN_RETENTION", 0.18, 0.02, 0.9)
        stream = earconf.flag("NUXIVA_EAR_ISOLATOR_STREAM", False)
        cpus = os.cpu_count() or 4
        threads = int(earconf.number("NUXIVA_EAR_ISOLATOR_THREADS", float(max(2, min(4, cpus // 2 or 2))), 1.0, 8.0))
        override = os.environ.get("NUXIVA_EAR_ISOLATOR_MODEL", "").strip()
        sha256 = os.environ.get("NUXIVA_EAR_ISOLATOR_SHA256", "").strip().lower()
        return cls(
            engine=engine,
            preset=preset,
            suppression_level=suppression,
            attenuation_limit_db=attenuation_cap,
            far_field_guard=far_field,
            min_retention=min_ret,
            stream_enabled=stream,
            threads=threads,
            model_override=override,
            expected_sha256=sha256,
        )


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while True:
            chunk = handle.read(1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def validate_onnx_path(raw_path: str | Path, allowed_roots: list[str] | None = None, expected_sha256: str = "") -> Path:
    text = str(raw_path).strip()
    if not text or "\x00" in text:
        raise ValueError("ear.isolator.path_invalid")
    native_validator = native_core.symbol("ear_validate_onnx_path")
    if native_validator is not None:
        canonical = Path(native_validator(text, allowed_roots))
    else:
        candidate = Path(text)
        if ".." in candidate.parts:
            raise ValueError("ear.isolator.path_traversal")
        if candidate.suffix.lower() != ".onnx":
            raise ValueError("ear.isolator.extension_invalid")
        canonical = candidate.resolve(strict=True)
        if not canonical.is_file():
            raise ValueError("ear.isolator.path_missing")
        size = canonical.stat().st_size
        if size <= 0 or size > MAX_ONNX_BYTES:
            raise ValueError("ear.isolator.size_invalid")
        if allowed_roots:
            resolved_roots = [Path(r).resolve() for r in allowed_roots if Path(r).exists()]
            if not any(canonical.is_relative_to(r) for r in resolved_roots):
                raise ValueError("ear.isolator.root_denied")
    if expected_sha256:
        if len(expected_sha256) != 64 or any(c not in "0123456789abcdef" for c in expected_sha256):
            raise ValueError("ear.isolator.sha256_invalid")
        if _sha256_file(canonical) != expected_sha256:
            raise ValueError("ear.isolator.sha256_mismatch")
    return canonical


def resolve_model_path(settings: IsolatorSettings) -> Path | None:
    if settings.model_override:
        return validate_onnx_path(settings.model_override, expected_sha256=settings.expected_sha256)
    commercial_dir = DEFAULT_ROOT / "commercial"
    candidates = [
        commercial_dir / f"{settings.preset}_int8.onnx",
        commercial_dir / f"{settings.preset}.onnx",
        DEFAULT_ROOT / f"{settings.preset}_int8.onnx",
    ]
    if not _is_commercial():
        research_dir = DEFAULT_ROOT / RESEARCH_SUBDIR
        candidates.extend([
            research_dir / settings.preset / "model_int8.onnx",
            research_dir / f"{settings.preset}_int8.onnx",
            research_dir / "model_int8.onnx",
        ])
    for candidate in candidates:
        if candidate.is_file():
            return validate_onnx_path(
                candidate,
                allowed_roots=[str(DEFAULT_ROOT)],
                expected_sha256=settings.expected_sha256,
            )
    return None


def _periodic_hann() -> np.ndarray:
    n = np.arange(WB_N_FFT, dtype=np.float64)
    return (0.5 - 0.5 * np.cos(2.0 * math.pi * n / WB_N_FFT)).astype(np.float32)


def _exact_inv_env(win: np.ndarray) -> np.ndarray:
    env = np.zeros(WB_HOP, dtype=np.float64)
    w = win.astype(np.float64)
    for start in range(0, WB_N_FFT, WB_HOP):
        piece = w[start:start + WB_HOP]
        env[:len(piece)] += piece * piece
    return (1.0 / np.maximum(env, 1e-12)).astype(np.float32)


class _PyFrontend:

    def __init__(self, suppression_level: float, attenuation_limit_db: float | None, input_gain_guard: bool, lookahead: int) -> None:
        self.wet = float(max(0.0, min(1.0, suppression_level / 100.0)))
        if attenuation_limit_db is not None and attenuation_limit_db >= 0.0:
            self.wet = min(self.wet, 1.0 - 10.0 ** (-attenuation_limit_db / 20.0))
        self.input_gain_guard = bool(input_gain_guard)
        self.lookahead = max(0, min(8, int(lookahead)))
        self.win = _periodic_hann()
        self.inv_env = _exact_inv_env(self.win)
        self.algorithmic_delay_samples = WB_PAD_LEFT + self.lookahead * WB_HOP
        self.reset()

    def reset(self) -> None:
        self.c_hist = np.zeros(WB_PAD_LEFT, dtype=np.float32)
        self.ola_delta = np.zeros(WB_N_FFT, dtype=np.float32)
        self.raw_fifo = np.zeros(WB_PAD_LEFT + (self.lookahead + 1) * WB_HOP, dtype=np.float32)
        self.gain_fifo = np.ones(self.algorithmic_delay_samples + WB_HOP, dtype=np.float32)
        self.gain = 1.0
        self.next_gain = 1.0
        self.x_fifo: list[np.ndarray] = []
        self.frame_pos = 0
        self.last_raw = np.zeros(WB_HOP, dtype=np.float32)
        self.last_gain = np.ones(WB_HOP, dtype=np.float32)

    def analyze_hop(self, frame: np.ndarray) -> tuple[np.ndarray, np.ndarray, bool, int]:
        c = np.nan_to_num(np.asarray(frame, dtype=np.float32).reshape(-1), nan=0.0, posinf=0.0, neginf=0.0)
        if c.size < WB_HOP:
            c = np.pad(c, (0, WB_HOP - c.size))
        else:
            c = c[:WB_HOP]
        if self.input_gain_guard:
            ramp = np.linspace(self.gain, self.next_gain, WB_HOP, dtype=np.float32)
            self.gain = self.next_gain
            rms = float(np.sqrt(np.mean(c * c)))
            target = min(10.0, max(1.0, 0.04 / max(rms, 1e-6))) if rms > 1e-5 else 1.0
            self.next_gain += (target - self.next_gain) * (0.12 if target > self.gain else 0.55)
            self.gain_fifo[:-WB_HOP] = self.gain_fifo[WB_HOP:]
            self.gain_fifo[-WB_HOP:] = ramp
            self.last_gain = self.gain_fifo[:WB_HOP].copy()
            c = c * ramp
        else:
            self.last_gain = np.ones(WB_HOP, dtype=np.float32)
        win_in = np.concatenate([self.c_hist, c])
        self.c_hist = win_in[WB_HOP:].copy()
        spec = np.fft.rfft(win_in * self.win, n=WB_N_FFT).astype(np.complex64)
        x_in = np.stack([spec.real, spec.imag], axis=-1).astype(np.float32)
        self.raw_fifo[:-WB_HOP] = self.raw_fifo[WB_HOP:]
        self.raw_fifo[-WB_HOP:] = c
        self.last_raw = self.raw_fifo[:WB_HOP].copy()
        pos = self.frame_pos
        self.frame_pos += 1
        self.x_fifo.append(x_in)
        if len(self.x_fifo) <= self.lookahead:
            return x_in, np.zeros_like(x_in), False, pos
        return x_in, self.x_fifo.pop(0), True, pos

    def synthesize_hop(self, delta_ri: np.ndarray, emit: bool) -> np.ndarray:
        if not emit:
            return np.zeros(WB_HOP, dtype=np.float32)
        d = np.nan_to_num(delta_ri.reshape(WB_BINS, 2), nan=0.0, posinf=0.0, neginf=0.0)
        delta_c = d[:, 0] + 1j * d[:, 1]
        frame_t = np.fft.irfft(delta_c, n=WB_N_FFT).astype(np.float32) * self.win
        self.ola_delta += frame_t
        out_delta = self.ola_delta[:WB_HOP] * self.inv_env
        self.ola_delta[:-WB_HOP] = self.ola_delta[WB_HOP:]
        self.ola_delta[-WB_HOP:] = 0.0
        mixed = (self.last_raw + self.wet * out_delta) / np.maximum(self.last_gain, 1e-6)
        return np.clip(mixed, -1.0, 1.0).astype(np.float32)


class NeuralIsolator:

    def __init__(self, onnx_path: Path, settings: IsolatorSettings, attenuation_override_db: float | None = None) -> None:
        import onnxruntime as ort

        so = ort.SessionOptions()
        so.intra_op_num_threads = settings.threads
        so.inter_op_num_threads = 1
        so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
        self.sess = ort.InferenceSession(str(onnx_path), so, providers=["CPUExecutionProvider"])
        self.onnx_path = onnx_path
        self.settings = settings
        self.lock = threading.Lock()

        ins = {inp.name: inp for inp in self.sess.get_inputs()}
        self.out_names = [o.name for o in self.sess.get_outputs()]
        if "x_in_ri" not in ins or "x_apply_ri" not in ins:
            raise ValueError("ear.isolator.graph_invalid")
        if int(ins["x_in_ri"].shape[2]) != WB_BINS:
            raise ValueError("ear.isolator.sample_rate_mismatch")

        self.n_layers = sum(1 for k in ins if k.startswith("ssm_"))
        self.n_attn = sum(1 for k in ins if k.startswith("k_cache_"))
        self.conv_shape = tuple(int(d) for d in ins["conv_0"].shape)
        self.ssm_shape = tuple(int(d) for d in ins["ssm_0"].shape)
        self.k_shapes = [tuple(int(d) for d in ins[f"k_cache_{j}"].shape) for j in range(self.n_attn)]
        self.v_shapes = [tuple(int(d) for d in ins[f"v_cache_{j}"].shape) for j in range(self.n_attn)]
        self.val_shapes = [tuple(int(d) for d in ins[f"kv_valid_{j}"].shape) for j in range(self.n_attn)]
        self.w_pasts = [int(s[2]) for s in self.k_shapes]
        self.half_hd = int(ins["rope_cos"].shape[1])
        self.inv_freq_f64 = 10000.0 ** (-np.arange(0, self.half_hd, dtype=np.float64) / float(self.half_hd))

        meta = self.sess.get_modelmeta().custom_metadata_map or {}
        lookahead = int(meta.get("lookahead_frames", WB_DEFAULT_LOOKAHEAD))
        cap = settings.attenuation_limit_db if attenuation_override_db is None else attenuation_override_db
        rust_fe = native_core.symbol("RustIsolatorFrontend")
        if rust_fe is not None:
            self._rust_fe = rust_fe(settings.suppression_level, cap, settings.far_field_guard, lookahead)
            self._py_fe = None
            self.algorithmic_delay_samples = int(self._rust_fe.algorithmic_delay_samples)
        else:
            self._rust_fe = None
            self._py_fe = _PyFrontend(settings.suppression_level, cap, settings.far_field_guard, lookahead)
            self.algorithmic_delay_samples = self._py_fe.algorithmic_delay_samples
        self.reset()

    def reset(self) -> None:
        if self._rust_fe is not None:
            self._rust_fe.reset()
        elif self._py_fe is not None:
            self._py_fe.reset()
        self.convs = [np.zeros(self.conv_shape, dtype=np.float32) for _ in range(self.n_layers)]
        self.ssms = [np.zeros(self.ssm_shape, dtype=np.float32) for _ in range(self.n_layers)]
        self.ks = [np.zeros(s, dtype=np.float32) for s in self.k_shapes]
        self.vs = [np.zeros(s, dtype=np.float32) for s in self.v_shapes]
        self.vals = [np.zeros(s, dtype=np.float32) for s in self.val_shapes]
        self.slots = [0 for _ in range(self.n_attn)]

    def step_10ms(self, frame_160: np.ndarray) -> np.ndarray:
        with self.lock:
            return self._step_unlocked(frame_160)

    def _step_unlocked(self, frame_160: np.ndarray) -> np.ndarray:
        if self._rust_fe is not None:
            raw = np.asarray(frame_160, dtype="<f4").reshape(-1)
            if raw.size < WB_HOP:
                raw = np.pad(raw, (0, WB_HOP - raw.size))
            else:
                raw = raw[:WB_HOP]
            x_in_b, x_app_b, emit, pos = self._rust_fe.analyze_hop(raw.tobytes())
            x_in = np.frombuffer(x_in_b, dtype="<f4").reshape(1, 1, WB_BINS, 2)
            x_app = np.frombuffer(x_app_b, dtype="<f4").reshape(1, 1, WB_BINS, 2)
        else:
            assert self._py_fe is not None
            x_in_2d, x_app_2d, emit, pos = self._py_fe.analyze_hop(frame_160)
            x_in = x_in_2d.reshape(1, 1, WB_BINS, 2)
            x_app = x_app_2d.reshape(1, 1, WB_BINS, 2)

        ang = (float(pos) * self.inv_freq_f64) % (2.0 * math.pi)
        feeds: dict[str, Any] = {
            "x_in_ri": x_in,
            "x_apply_ri": x_app,
            "rope_cos": np.cos(ang).astype(np.float32).reshape(1, self.half_hd),
            "rope_sin": np.sin(ang).astype(np.float32).reshape(1, self.half_hd),
        }
        for i in range(self.n_layers):
            feeds[f"conv_{i}"] = self.convs[i]
            feeds[f"ssm_{i}"] = self.ssms[i]
        for j in range(self.n_attn):
            feeds[f"k_cache_{j}"] = self.ks[j]
            feeds[f"v_cache_{j}"] = self.vs[j]
            feeds[f"kv_valid_{j}"] = self.vals[j]

        outs = self.sess.run(self.out_names, feeds)
        delta_ri = outs[0]
        kv_base = 1 + 2 * self.n_layers
        for i in range(self.n_layers):
            u_cur = outs[1 + i]
            self.convs[i][:, :, :-1] = self.convs[i][:, :, 1:]
            self.convs[i][:, :, -1] = np.asarray(u_cur, dtype=np.float32).reshape(self.convs[i].shape[:-1])
            self.ssms[i] = outs[1 + self.n_layers + i]
        for j in range(self.n_attn):
            slot = self.slots[j]
            self.ks[j][:, :, slot, :] = outs[kv_base + 2 * j][:, :, 0, :]
            self.vs[j][:, :, slot, :] = outs[kv_base + 2 * j + 1][:, :, 0, :]
            self.vals[j][..., slot] = 1.0
            self.slots[j] = (slot + 1) % self.w_pasts[j]

        if self._rust_fe is not None:
            delta_bytes = np.asarray(delta_ri, dtype="<f4").reshape(-1).tobytes()
            out_bytes = self._rust_fe.synthesize_hop(delta_bytes, bool(emit))
            return np.frombuffer(out_bytes, dtype="<f4").copy()
        assert self._py_fe is not None
        return self._py_fe.synthesize_hop(np.asarray(delta_ri, dtype=np.float32), bool(emit))

    def process_utterance(self, audio: np.ndarray) -> np.ndarray:
        x = np.asarray(audio, dtype=np.float32).reshape(-1)
        orig_len = x.size
        if orig_len == 0:
            return x.copy()
        with self.lock:
            self.reset()
            delay = self.algorithmic_delay_samples
            total = orig_len + delay + WB_FLUSH_FRAMES * WB_HOP
            n_hops = (total + WB_HOP - 1) // WB_HOP
            padded = np.pad(x, (0, n_hops * WB_HOP - orig_len))
            chunks = [self._step_unlocked(padded[i * WB_HOP:(i + 1) * WB_HOP]) for i in range(n_hops)]
            full = np.concatenate(chunks)
            return full[delay:delay + orig_len].astype(np.float32)


def apply_energy_drop_guard(isolated: np.ndarray, fallback: np.ndarray, min_retention: float = 0.18) -> tuple[np.ndarray, bool]:
    iso = np.asarray(isolated, dtype=np.float32).reshape(-1)
    fb = np.asarray(fallback, dtype=np.float32).reshape(-1)
    n = min(iso.size, fb.size)
    if n == 0:
        return np.zeros(0, dtype=np.float32), False
    native_fn = native_core.symbol("ear_energy_drop_guard")
    if native_fn is not None:
        out_b, triggered = native_fn(
            iso[:n].astype("<f4").tobytes(),
            fb[:n].astype("<f4").tobytes(),
            float(min_retention),
        )
        return np.frombuffer(out_b, dtype="<f4").copy(), bool(triggered)
    fb_rms = float(np.sqrt(np.mean(fb[:n] * fb[:n])))
    iso_rms = float(np.sqrt(np.mean(iso[:n] * iso[:n])))
    if fb_rms < 1e-4:
        return iso[:n].copy(), False
    retention = iso_rms / max(fb_rms, 1e-12)
    if retention >= min_retention:
        return iso[:n].copy(), False
    iso_w = max(0.0, min(1.0, retention / max(min_retention, 1e-6)))
    blended = np.clip(iso[:n] * iso_w + fb[:n] * (1.0 - iso_w), -1.0, 1.0).astype(np.float32)
    return blended, True


def snr_probe_mode(audio: np.ndarray, noise_rms: float) -> tuple[str, float]:
    x = np.asarray(audio, dtype=np.float32).reshape(-1)
    native_fn = native_core.symbol("ear_snr_probe_mode")
    if native_fn is not None:
        mode, snr_db = native_fn(x.astype("<f4").tobytes(), float(noise_rms))
        return str(mode), float(snr_db)
    rms = float(np.sqrt(np.mean(x * x))) if x.size else 0.0
    floor = max(1e-5, float(noise_rms)) if math.isfinite(noise_rms) else 1e-4
    snr_db = 20.0 * math.log10(max(rms, 1e-6) / floor)
    if snr_db >= 18.0:
        return "dry", snr_db
    if snr_db >= 8.0:
        return "hybrid", snr_db
    return "isolated", snr_db


_STATE: dict[str, Any] = {"tried": False, "utterance": None, "stream": None}
_INIT_LOCK = threading.Lock()


def reset_cache() -> None:
    with _INIT_LOCK:
        _STATE["tried"] = False
        _STATE["utterance"] = None
        _STATE["stream"] = None


def get_utterance_isolator() -> NeuralIsolator | None:
    settings = IsolatorSettings.from_env()
    if settings.engine in ("spectral", "deepfilternet"):
        return None
    with _INIT_LOCK:
        if _STATE["tried"]:
            return _STATE["utterance"]
        _STATE["tried"] = True
        try:
            model_path = resolve_model_path(settings)
            if model_path is None:
                return None
            _STATE["utterance"] = NeuralIsolator(model_path, settings)
            log.info("HarmoChrono isolator ready: %s (preset=%s)", model_path.name, settings.preset)
            return _STATE["utterance"]
        except (ImportError, OSError, RuntimeError, ValueError) as exc:
            log.warning("HarmoChrono isolator unavailable: %s", exc)
            _STATE["utterance"] = None
            return None


def get_stream_isolator() -> NeuralIsolator | None:
    settings = IsolatorSettings.from_env()
    if not settings.stream_enabled or settings.engine in ("spectral", "deepfilternet"):
        return None
    with _INIT_LOCK:
        if _STATE["stream"] is not None:
            return _STATE["stream"]
        try:
            model_path = resolve_model_path(settings)
            if model_path is None:
                return None
            _STATE["stream"] = NeuralIsolator(model_path, settings)
            return _STATE["stream"]
        except (ImportError, OSError, RuntimeError, ValueError) as exc:
            log.warning("HarmoChrono stream isolator unavailable: %s", exc)
            return None
