import { Radar, ChevronRight, Loader2 } from 'lucide-react';
import type { WizardApi } from './useWizard';
import { FIELD, LABEL, PRIMARY, SECONDARY } from './fieldClass';

interface Props {
  readonly w: WizardApi;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

export function StepFind({ w, t }: Props) {
  return (
    <div className="flex flex-col gap-5">
      <p className="text-sm text-on-surface-variant">{t('find_intro')}</p>
      <div className="flex flex-wrap gap-2">
        <button type="button" onClick={() => void w.scan()} disabled={w.scanning} className={PRIMARY}>
          {w.scanning ? <Loader2 className="h-4 w-4 animate-spin" /> : <Radar className="h-4 w-4" />}
          <span>{w.scanning ? t('find_scanning') : t('find_scan')}</span>
        </button>
      </div>
      {w.scanned && w.hosts.length === 0 && !w.scanning && <p className="text-xs text-on-surface-variant">{t('find_none')}</p>}
      {w.hosts.length > 0 && (
        <ul className="os-tiles [--tile-min:16rem]" aria-live="polite">
          {w.hosts.map((h) => (
            <li key={h.host}>
              <button
                type="button"
                onClick={() => w.pick(h.host)}
                className="flex w-full items-center justify-between gap-3 rounded-xl border border-outline-variant bg-surface-container-high p-3 text-left hover:border-primary"
              >
                <span className="min-w-0">
                  <span className="block truncate text-sm font-bold text-on-surface">{h.name || h.host}</span>
                  <span className="block truncate text-[11px] text-on-surface-variant">
                    {h.host}
                    {h.onvif ? ` · ${t('find_onvif')}` : ''}
                    {h.known ? ` · ${t('find_known')}` : ''}
                  </span>
                </span>
                <ChevronRight className="h-4 w-4 shrink-0 text-on-surface-variant" />
              </button>
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex flex-col gap-2 border-t border-outline-variant/40 pt-4 sm:flex-row sm:items-end"
        onSubmit={(e) => {
          e.preventDefault();
          if (w.access.host.trim() !== '') {
            w.pick(w.access.host.trim());
          }
        }}
      >
        <div className="flex-1">
          <label className={LABEL} htmlFor="cam-wiz-manual">
            {t('find_manual')}
          </label>
          <input
            id="cam-wiz-manual"
            type="text"
            inputMode="url"
            autoComplete="off"
            spellCheck={false}
            maxLength={253}
            value={w.access.host}
            onChange={(e) => w.patchAccess({ host: e.target.value })}
            placeholder="192.168.1.20"
            className={FIELD}
          />
        </div>
        <button type="submit" disabled={w.access.host.trim() === ''} className={SECONDARY}>
          <span>{t('next')}</span>
        </button>
      </form>
    </div>
  );
}
