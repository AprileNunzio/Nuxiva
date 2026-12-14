import React, { useState } from 'react';
import { AlertTriangle, ShieldAlert, ShieldCheck } from 'lucide-react';
import { Btn } from '../../shared/kit';
import { gdprErasePerson } from '../api';
import { EarPerson, TelemetrySnapshot } from '../types';

interface Props {
  readonly telemetry: TelemetrySnapshot | null;
  readonly people: readonly EarPerson[];
  readonly busy: boolean;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
  readonly run: (task: () => Promise<unknown>, code: string) => Promise<unknown>;
  readonly onErased: () => void;
}

export const EnterpriseTelemetryPanel: React.FC<Props> = ({ telemetry, people, busy, t, run, onErased }) => {
  const [slug, setSlug] = useState(people[0]?.slug ?? '');
  const [confirmErase, setConfirmErase] = useState(false);
  const [receipt, setReceipt] = useState('');

  const selectedSlug = slug || people[0]?.slug || '';

  const erase = async () => {
    if (!selectedSlug) return;
    if (!confirmErase) {
      setConfirmErase(true);
      return;
    }
    setConfirmErase(false);
    const res = (await run(() => gdprErasePerson(selectedSlug), 'gdpr_erase_failed')) as { receipt?: string } | null;
    if (res?.receipt) {
      setReceipt(res.receipt.slice(0, 16));
      onErased();
    }
  };

  return (
    <div className="grid gap-3 text-xs">
      <div className="grid grid-cols-1 gap-2 cq-sm:grid-cols-3">
        <div className="rounded-lg border border-slate-200/80 bg-slate-50/70 px-3 py-2">
          <div className="text-[11px] text-slate-500">{t('ent_dual_model')}</div>
          <div className="mt-0.5 font-semibold text-slate-800">
            {telemetry?.ecapaReady ? t('ent_state_ready') : t('ent_state_standby')}
          </div>
        </div>
        <div className="rounded-lg border border-slate-200/80 bg-slate-50/70 px-3 py-2">
          <div className="text-[11px] text-slate-500">{t('ent_tse_engine')}</div>
          <div className="mt-0.5 font-semibold text-slate-800">
            {telemetry?.tseReady ? t('ent_state_ready') : t('ent_state_standby')}
          </div>
        </div>
        <div className="rounded-lg border border-slate-200/80 bg-slate-50/70 px-3 py-2">
          <div className="text-[11px] text-slate-500">{t('ent_crdt_synced')}</div>
          <div className="mt-0.5 font-semibold text-slate-800">{telemetry?.crdtEntries ?? 0}</div>
        </div>
      </div>

      {telemetry && telemetry.rooms.length > 0 ? (
        <div className="grid grid-cols-1 gap-2 cq-sm:grid-cols-2">
          {telemetry.rooms.map((room) => (
            <div key={room.room} className="rounded-lg border border-slate-200/80 bg-white px-3 py-2">
              <div className="flex items-center justify-between gap-2">
                <span className="font-semibold text-slate-800">{room.room}</span>
                {room.driftAlert ? (
                  <span className="inline-flex items-center gap-1 rounded-full bg-rose-100 px-2 py-0.5 text-[10px] font-medium text-rose-800">
                    <AlertTriangle className="h-3 w-3" aria-hidden="true" />
                    {t('ent_drift_alert')}
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1 rounded-full bg-emerald-100 px-2 py-0.5 text-[10px] font-medium text-emerald-800">
                    <ShieldCheck className="h-3 w-3" aria-hidden="true" />
                    {t('ent_snr_ok')}
                  </span>
                )}
              </div>
              <div className="mt-1 text-[11px] text-slate-500">
                {t('ent_room_stats', {
                  snr: room.currentSnrDb.toFixed(1),
                  base: room.baselineSnrDb.toFixed(1),
                  pct: Math.round(room.agreementAvg * 100),
                })}
              </div>
            </div>
          ))}
        </div>
      ) : (
        <p className="text-slate-500">{t('ent_no_rooms')}</p>
      )}

      {people.length > 0 ? (
        <div className="rounded-lg border border-rose-200/70 bg-rose-50/40 p-3">
          <div className="flex items-center gap-1.5 font-semibold text-rose-900">
            <ShieldAlert className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{t('ent_gdpr_title')}</span>
          </div>
          <div className="mt-2 grid grid-cols-1 gap-2 cq-sm:grid-cols-2">
            <select
              value={selectedSlug}
              onChange={(e) => {
                setSlug(e.target.value);
                setConfirmErase(false);
              }}
              aria-label={t('idiolect_person')}
              className="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800"
            >
              {people.map((p) => (
                <option key={p.slug} value={p.slug}>{p.name}</option>
              ))}
            </select>
            <Btn tone="rose" busy={busy} disabled={!selectedSlug} onClick={() => void erase()}>
              {t(confirmErase ? 'ent_gdpr_confirm' : 'ent_gdpr_erase')}
            </Btn>
          </div>
          {receipt ? (
            <p className="mt-2 text-[11px] font-medium text-rose-800">
              {t('ent_gdpr_receipt', { hash: receipt })}
            </p>
          ) : null}
        </div>
      ) : null}
    </div>
  );
};
