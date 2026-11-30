const KEY = 'nuxiva_profile_chooser_dismissed';

export function wasDismissed(storage: Pick<Storage, 'getItem'> = window.sessionStorage): boolean {
  try {
    return storage.getItem(KEY) === '1';
  } catch {
    return false;
  }
}

export function markDismissed(storage: Pick<Storage, 'setItem'> = window.sessionStorage): void {
  try {
    storage.setItem(KEY, '1');
  } catch {
    return;
  }
}

export function shouldOffer(chosen: boolean, dismissed: boolean): boolean {
  return !chosen && !dismissed;
}
