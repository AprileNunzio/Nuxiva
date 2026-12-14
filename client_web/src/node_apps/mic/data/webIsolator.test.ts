import { describe, expect, it } from 'vitest';
import {
  FarFieldGainGuard,
  WB_HOP,
  applyEnergyDropGuard,
  buildWorkletProcessorSource,
  computeWetMix,
  detectWebIsolatorCapabilities,
  rmsFloat32,
  validateSameOriginOnnxUrl,
} from './webIsolator';

function sine(len: number, freq: number, amp: number): Float32Array {
  const out = new Float32Array(len);
  for (let i = 0; i < len; i += 1) {
    out[i] = amp * Math.sin((2 * Math.PI * freq * i) / 16000);
  }
  return out;
}

describe('webIsolator', () => {
  it('caps wet mix according to attenuation limit dB', () => {
    const wet = computeWetMix(100, 12);
    expect(wet).toBeGreaterThan(0.7);
    expect(wet).toBeLessThan(0.76);
    expect(computeWetMix(50, null)).toBeCloseTo(0.5, 4);
  });

  it('rejects traversal, bad extension, and insecure URLs', () => {
    expect(() => validateSameOriginOnnxUrl('/models/../evil.onnx')).toThrow('mic.isolator.url_invalid');
    expect(() => validateSameOriginOnnxUrl('/models/model.bin')).toThrow('mic.isolator.extension_invalid');
    expect(() => validateSameOriginOnnxUrl('http://example.com/model.onnx')).toThrow('mic.isolator.protocol_invalid');
    expect(validateSameOriginOnnxUrl('/static/isolator/base_16k.onnx')).toBe('/static/isolator/base_16k.onnx');
  });

  it('rescues over-suppressed far-field speech with energy drop guard', () => {
    const fallback = sine(1600, 440, 0.06);
    const suppressed = sine(1600, 440, 0.001);
    const res = applyEnergyDropGuard(suppressed, fallback, 0.18);
    expect(res.triggered).toBe(true);
    expect(rmsFloat32(res.output)).toBeGreaterThan(rmsFloat32(suppressed) * 5);
  });

  it('lifts quiet hop and compensates delayed gain cleanly', () => {
    const guard = new FarFieldGainGuard(0, true);
    const quiet = sine(WB_HOP, 320, 0.008);
    const { guarded, alignedGain } = guard.applyHop(quiet);
    const restored = guard.compensateHop(guarded, alignedGain);
    expect(restored.length).toBe(WB_HOP);
    expect(rmsFloat32(restored)).toBeCloseTo(rmsFloat32(quiet), 3);
  });

  it('detects runtime capabilities and produces worklet source', () => {
    const caps = detectWebIsolatorCapabilities();
    expect(['webgpu', 'wasm', 'dsp']).toContain(caps.backend);
    expect(buildWorkletProcessorSource()).toContain('registerProcessor("nuxiva-isolator-tap"');
  });
});
