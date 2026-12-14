export const WB_SAMPLE_RATE = 16000;
export const WB_N_FFT = 640;
export const WB_HOP = 160;
export const WB_BINS = WB_N_FFT / 2 + 1;
export const WB_PAD_LEFT = WB_N_FFT - WB_HOP;

export interface WebIsolatorOptions {
  readonly suppressionLevel?: number;
  readonly attenuationLimitDb?: number | null;
  readonly farFieldGuard?: boolean;
  readonly minRetention?: number;
}

export interface WebIsolatorCapabilities {
  readonly webgpu: boolean;
  readonly wasm: boolean;
  readonly audioWorklet: boolean;
  readonly secureContext: boolean;
  readonly backend: 'webgpu' | 'wasm' | 'dsp';
}

export function detectWebIsolatorCapabilities(): WebIsolatorCapabilities {
  const hasWindow = typeof window !== 'undefined';
  const hasNav = typeof navigator !== 'undefined';
  const secureContext = hasWindow ? Boolean(window.isSecureContext) : false;
  const webgpu = hasNav && 'gpu' in navigator && Boolean((navigator as { gpu?: unknown }).gpu);
  const wasm = typeof WebAssembly === 'object' && typeof WebAssembly.instantiate === 'function';
  const audioWorklet = typeof AudioWorkletNode !== 'undefined';
  const backend = webgpu ? 'webgpu' : wasm ? 'wasm' : 'dsp';
  return { webgpu, wasm, audioWorklet, secureContext, backend };
}

export function validateSameOriginOnnxUrl(rawUrl: string): string {
  const trimmed = rawUrl.trim();
  if (!trimmed || trimmed.includes('\0') || trimmed.includes('..')) {
    throw new Error('mic.isolator.url_invalid');
  }
  if (!trimmed.toLowerCase().endsWith('.onnx')) {
    throw new Error('mic.isolator.extension_invalid');
  }
  if (trimmed.startsWith('/')) {
    return trimmed;
  }
  const parsed = new URL(trimmed);
  if (parsed.protocol !== 'https:') {
    throw new Error('mic.isolator.protocol_invalid');
  }
  if (typeof window !== 'undefined' && parsed.origin !== window.location.origin) {
    throw new Error('mic.isolator.origin_denied');
  }
  return parsed.toString();
}

export function computeWetMix(suppressionLevel: number, attenuationLimitDb: number | null): number {
  const safeSupp = Number.isFinite(suppressionLevel) ? Math.min(100, Math.max(0, suppressionLevel)) : 100;
  let wet = safeSupp / 100;
  if (attenuationLimitDb !== null && Number.isFinite(attenuationLimitDb) && attenuationLimitDb >= 0) {
    const cap = 1 - Math.pow(10, -Math.min(60, attenuationLimitDb) / 20);
    wet = Math.min(wet, Math.min(1, Math.max(0, cap)));
  }
  return wet;
}

export function rmsFloat32(samples: Float32Array): number {
  if (samples.length === 0) {
    return 0;
  }
  let sum = 0;
  for (let i = 0; i < samples.length; i += 1) {
    const v = Number.isFinite(samples[i]) ? samples[i] : 0;
    sum += v * v;
  }
  return Math.sqrt(sum / samples.length);
}

export function applyEnergyDropGuard(
  isolated: Float32Array,
  fallback: Float32Array,
  minRetention = 0.18,
): { readonly output: Float32Array; readonly triggered: boolean } {
  const n = Math.min(isolated.length, fallback.length);
  const output = new Float32Array(n);
  if (n === 0) {
    return { output, triggered: false };
  }
  const safeRet = Number.isFinite(minRetention) ? Math.min(0.9, Math.max(0.02, minRetention)) : 0.18;
  const fbSlice = fallback.subarray(0, n);
  const isoSlice = isolated.subarray(0, n);
  const fbRms = rmsFloat32(fbSlice);
  const isoRms = rmsFloat32(isoSlice);
  if (fbRms < 1e-4) {
    output.set(isoSlice);
    return { output, triggered: false };
  }
  const retention = isoRms / Math.max(fbRms, 1e-12);
  if (retention >= safeRet) {
    output.set(isoSlice);
    return { output, triggered: false };
  }
  const isoWeight = Math.min(1, Math.max(0, retention / safeRet));
  const fbWeight = 1 - isoWeight;
  for (let i = 0; i < n; i += 1) {
    const a = Number.isFinite(isoSlice[i]) ? isoSlice[i] : 0;
    const b = Number.isFinite(fbSlice[i]) ? fbSlice[i] : 0;
    output[i] = Math.min(1, Math.max(-1, a * isoWeight + b * fbWeight));
  }
  return { output, triggered: true };
}

export class FarFieldGainGuard {
  private gain = 1;
  private nextGain = 1;
  private readonly fifo: Float32Array;
  private readonly enabled: boolean;

  constructor(delaySamples = WB_PAD_LEFT + 2 * WB_HOP, enabled = true) {
    this.enabled = enabled;
    this.fifo = new Float32Array(Math.max(WB_HOP, delaySamples + WB_HOP));
    this.fifo.fill(1);
  }

  reset(): void {
    this.gain = 1;
    this.nextGain = 1;
    this.fifo.fill(1);
  }

  applyHop(frame: Float32Array): { readonly guarded: Float32Array; readonly alignedGain: Float32Array } {
    const clean = new Float32Array(WB_HOP);
    for (let i = 0; i < WB_HOP && i < frame.length; i += 1) {
      clean[i] = Number.isFinite(frame[i]) ? frame[i] : 0;
    }
    const alignedGain = new Float32Array(WB_HOP);
    if (!this.enabled) {
      alignedGain.fill(1);
      return { guarded: clean, alignedGain };
    }
    const g0 = this.gain;
    const g1 = this.nextGain;
    this.gain = g1;
    const ramp = new Float32Array(WB_HOP);
    const denom = Math.max(1, WB_HOP - 1);
    for (let i = 0; i < WB_HOP; i += 1) {
      ramp[i] = g0 + ((g1 - g0) * i) / denom;
    }
    const rms = rmsFloat32(clean);
    const target = rms > 1e-5 ? Math.min(10, Math.max(1, 0.04 / Math.max(rms, 1e-6))) : 1;
    const alpha = target > g0 ? 0.12 : 0.55;
    this.nextGain += (target - this.nextGain) * alpha;
    this.fifo.copyWithin(0, WB_HOP);
    this.fifo.set(ramp, this.fifo.length - WB_HOP);
    alignedGain.set(this.fifo.subarray(0, WB_HOP));
    for (let i = 0; i < WB_HOP; i += 1) {
      clean[i] *= ramp[i];
    }
    return { guarded: clean, alignedGain };
  }

  compensateHop(samples: Float32Array, alignedGain: Float32Array): Float32Array {
    const out = new Float32Array(samples.length);
    for (let i = 0; i < samples.length; i += 1) {
      const g = Math.max(1e-6, alignedGain[i] ?? 1);
      const v = (Number.isFinite(samples[i]) ? samples[i] : 0) / g;
      out[i] = Math.min(1, Math.max(-1, v));
    }
    return out;
  }
}

export function buildWorkletProcessorSource(): string {
  return [
    'class NuxivaIsolatorTap extends AudioWorkletProcessor {',
    '  process(inputs) {',
    '    const ch = inputs[0] && inputs[0][0];',
    '    if (ch) this.port.postMessage(ch.slice(0));',
    '    return true;',
    '  }',
    '}',
    'registerProcessor("nuxiva-isolator-tap", NuxivaIsolatorTap);',
  ].join('\n');
}
