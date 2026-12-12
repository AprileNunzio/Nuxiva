const KNOWN = new Set([
  'cam.net.denied',
  'cam.net.unreachable',
  'cam.net.timeout',
  'cam.auth.failed',
  'cam.auth.locked',
  'cam.stream.none',
  'cam.input.invalid',
  'cam.engine.missing',
  'cam.session.busy',
  'cam.session.unknown',
  'cam.session.not_ready',
  'cam.room.unknown',
]);

export function errorKey(code: string): string {
  return KNOWN.has(code) ? `err_${code.replace(/\./g, '_')}` : 'err_generic';
}

export function warningKey(code: string): string {
  return `warn_${code.replace(/^cam\.warning\./, '').replace(/\./g, '_')}`;
}

export function stageKey(stage: string): string {
  return `stage_${stage}`;
}
