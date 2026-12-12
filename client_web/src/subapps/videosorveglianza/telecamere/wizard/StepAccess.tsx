import { useState } from 'react';
import { ChevronDown, Eye, EyeOff } from 'lucide-react';
import type { WizardApi } from './useWizard';
import { FIELD, LABEL, PRIMARY, SECONDARY } from './fieldClass';

interface Props {
  readonly w: WizardApi;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

export function StepAccess({ w, t }: Props) {
  const [reveal, setReveal] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  const ready = w.access.host.trim() !== '' && w.access.user !== '';
  return (
    <form
      className="flex flex-col gap-4"
      autoComplete="off"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) {
          void w.analyze();
        }
      }}
    >
      <p className="text-sm text-on-surface-variant">{t('access_intro')}</p>
      <div className="os-tiles [--tile-min:14rem]">
        <div>
          <label className={LABEL} htmlFor="cam-wiz-host">
            {t('access_host')}
          </label>
          <input
            id="cam-wiz-host"
            type="text"
            inputMode="url"
            autoComplete="off"
            spellCheck={false}
            maxLength={253}
            required
            value={w.access.host}
            onChange={(e) => w.patchAccess({ host: e.target.value })}
            className={FIELD}
          />
        </div>
        <div>
          <label className={LABEL} htmlFor="cam-wiz-user">
            {t('access_user')}
          </label>
          <input
            id="cam-wiz-user"
            type="text"
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            maxLength={128}
            value={w.access.user}
            onChange={(e) => w.patchAccess({ user: e.target.value })}
            className={FIELD}
          />
        </div>
        <div>
          <label className={LABEL} htmlFor="cam-wiz-pass">
            {t('access_password')}
          </label>
          <div className="relative">
            <input
              id="cam-wiz-pass"
              type={reveal ? 'text' : 'password'}
              autoComplete="new-password"
              spellCheck={false}
              maxLength={128}
              value={w.access.password}
              onChange={(e) => w.patchAccess({ password: e.target.value })}
              className={`${FIELD} pr-10`}
            />
            <button
              type="button"
              onClick={() => setReveal((v) => !v)}
              aria-label={t(reveal ? 'access_hide' : 'access_show')}
              className="absolute inset-y-0 right-2 flex items-center text-on-surface-variant"
            >
              {reveal ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
            </button>
          </div>
        </div>
      </div>
      <button
        type="button"
        onClick={() => setAdvanced((v) => !v)}
        aria-expanded={advanced}
        className="flex w-fit items-center gap-1 text-xs font-semibold text-primary"
      >
        <ChevronDown className={`h-4 w-4 transition-transform ${advanced ? 'rotate-180' : ''}`} />
        <span>{t('access_advanced')}</span>
      </button>
      {advanced && (
        <div className="flex flex-col gap-3 rounded-xl border border-outline-variant/60 p-3">
          <div className="max-w-[10rem]">
            <label className={LABEL} htmlFor="cam-wiz-port">
              {t('access_port')}
            </label>
            <input
              id="cam-wiz-port"
              type="text"
              inputMode="numeric"
              pattern="[0-9]{0,5}"
              maxLength={5}
              value={w.access.port}
              onChange={(e) => w.patchAccess({ port: e.target.value.replace(/\D/g, '') })}
              placeholder="80"
              className={FIELD}
            />
          </div>
          <label className="flex items-start gap-2 text-xs text-on-surface">
            <input
              type="checkbox"
              checked={w.access.allowBasic}
              onChange={(e) => w.patchAccess({ allowBasic: e.target.checked })}
              className="mt-0.5"
            />
            <span>
              <span className="block font-semibold">{t('access_basic')}</span>
              <span className="block text-on-surface-variant">{t('access_basic_hint')}</span>
            </span>
          </label>
        </div>
      )}
      <div className="flex flex-wrap justify-end gap-2">
        <button type="button" onClick={w.back} className={SECONDARY}>
          {t('back')}
        </button>
        <button type="submit" disabled={!ready || w.busy} className={PRIMARY}>
          {t('access_start')}
        </button>
      </div>
    </form>
  );
}
