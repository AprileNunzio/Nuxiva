export const MAX_FLASH_HZ = 3;
export const MIN_FRAME_INTERVAL_MS = Math.ceil(1000 / MAX_FLASH_HZ) + 1;

export function safeFrameInterval(requestedMs: number): number {
  if (!Number.isFinite(requestedMs)) {
    return MIN_FRAME_INTERVAL_MS;
  }
  return Math.max(MIN_FRAME_INTERVAL_MS, Math.round(requestedMs));
}
