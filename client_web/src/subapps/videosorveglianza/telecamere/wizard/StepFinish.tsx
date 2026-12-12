import { Check } from 'lucide-react';
import type { WizardApi } from './useWizard';
import { FIELD, LABEL, PRIMARY, SECONDARY } from './fieldClass';

interface Props {
  readonly w: WizardApi;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

const RETENTIONS = [5, 15, 60];

export function StepFinish({ w, t }: Props) {
  const { finish } = w;
  const floorName = (id: string) => w.floors.find((f) => f.id === id)?.name ?? '';
  const ready = finish.name.trim() !== '' && finish.consent;
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) {
          void w.submit();
        }
      }}
    >
      <div className="os-tiles [--tile-min:14rem]">
        <div>
          <label className={LABEL} htmlFor="cam-wiz-name">
            {t('finish_name')}
          </label>
          <input
            id="cam-wiz-name"
            type="text"
            maxLength={60}
            required
            value={finish.name}
            onChange={(e) => w.patchFinish({ name: e.target.value })}
            className={FIELD}
          />
        </div>
        <div>
          <label className={LABEL} htmlFor="cam-wiz-room">
            {t('finish_room')}
          </label>
          <select id="cam-wiz-room" value={finish.roomId} onChange={(e) => w.patchFinish({ roomId: e.target.value })} className={FIELD}>
            <option value="">{t('finish_room_none')}</option>
            {w.rooms.map((r) => (
              <option key={r.id} value={r.id}>
                {floorName(r.floor_id) ? `${floorName(r.floor_id)} · ${r.name}` : r.name}
              </option>
            ))}
          </select>
        </div>
        <div>
          <label className={LABEL} htmlFor="cam-wiz-ret">
            {t('finish_retention')}
          </label>
          <select
            id="cam-wiz-ret"
            value={finish.retention}
            onChange={(e) => w.patchFinish({ retention: Number(e.target.value) })}
            className={FIELD}
          >
            {RETENTIONS.map((m) => (
              <option key={m} value={m}>
                {t('minutes', { n: m })}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div className="flex flex-col gap-2">
        <label className="flex items-center gap-2 text-xs text-on-surface">
          <input type="checkbox" checked={finish.enabled} onChange={(e) => w.patchFinish({ enabled: e.target.checked })} />
          <span>{t('finish_enabled')}</span>
        </label>
        <label className="flex items-center gap-2 text-xs text-on-surface">
          <input type="checkbox" checked={finish.record} onChange={(e) => w.patchFinish({ record: e.target.checked })} />
          <span>{t('finish_record')}</span>
        </label>
        <label className="flex items-start gap-2 rounded-xl border border-outline-variant/60 p-3 text-xs text-on-surface">
          <input type="checkbox" className="mt-0.5" checked={finish.consent} onChange={(e) => w.patchFinish({ consent: e.target.checked })} />
          <span>{t('finish_responsibility')}</span>
        </label>
      </div>
      <div className="flex flex-wrap justify-end gap-2">
        <button type="button" onClick={w.back} className={SECONDARY}>
          {t('back')}
        </button>
        <button type="submit" disabled={!ready || w.busy} className={PRIMARY}>
          <Check className="h-3.5 w-3.5" />
          <span>{t('finish_save')}</span>
        </button>
      </div>
    </form>
  );
}
