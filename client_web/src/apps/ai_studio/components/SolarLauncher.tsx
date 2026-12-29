import React, { useCallback, useEffect, useState } from 'react';
import { useStudioI18n } from '../scope';
import { SolarError, solarAccounts, solarEnter, solarGrant, solarRevoke, submitToSolar } from '../solarApi';
import type { SolarAccount } from '../solarApi';

type Notice = 'granted' | 'unreachable' | null;

export const SolarLauncher: React.FC = () => {
  const { t } = useStudioI18n();
  const [notice, setNotice] = useState<Notice>(null);
  const [admin, setAdmin] = useState(false);
  const [open, setOpen] = useState(false);
  const [accounts, setAccounts] = useState<SolarAccount[]>([]);
  const [uid, setUid] = useState('');
  const [failed, setFailed] = useState(false);

  const reload = useCallback(async () => {
    try {
      setAccounts(await solarAccounts());
      setAdmin(true);
    } catch (error) {
      if (!(error instanceof SolarError)) throw error;
      setAdmin(false);
    }
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  const enter = async () => {
    setNotice(null);
    try {
      submitToSolar(await solarEnter());
    } catch (error) {
      if (!(error instanceof SolarError)) throw error;
      setNotice(error.status === 403 ? 'granted' : 'unreachable');
    }
  };

  const change = async (action: () => Promise<unknown>) => {
    setFailed(false);
    try {
      await action();
      await reload();
    } catch (error) {
      if (!(error instanceof SolarError)) throw error;
      setFailed(true);
    }
  };

  return (
    <div className="space-y-2">
      <button
        type="button"
        onClick={() => void enter()}
        className="w-full py-2 px-3 rounded-xl border border-cyan-700/60 text-cyan-200 text-xs font-medium hover:bg-cyan-950/40 transition-all"
      >
        {t('open_solar')}
      </button>
      {notice === 'granted' && <p role="alert" className="text-[11px] text-amber-300">{t('solar_not_granted')}</p>}
      {notice === 'unreachable' && <p role="alert" className="text-[11px] text-red-300">{t('solar_unreachable')}</p>}
      {admin && (
        <button type="button" onClick={() => setOpen(!open)} className="w-full text-[11px] text-slate-300 underline">
          {t('solar_accounts_manage')}
        </button>
      )}
      {admin && open && (
        <div className="rounded-lg border border-slate-700 p-2 space-y-2">
          <h3 className="text-xs font-semibold text-slate-200">{t('solar_accounts_title')}</h3>
          {accounts.length === 0 && <p className="text-[11px] text-slate-400">{t('solar_accounts_empty')}</p>}
          <ul className="space-y-1">
            {accounts.map((account) => (
              <li key={account.uid} className="flex items-center justify-between gap-2 text-[11px] text-slate-200">
                <span className="truncate">{account.uid}{account.pending ? ` (${t('solar_accounts_pending')})` : ''}</span>
                {account.active ? (
                  <button type="button" className="text-red-300 underline" onClick={() => void change(() => solarRevoke(account.uid))}>
                    {t('solar_accounts_revoke')}
                  </button>
                ) : (
                  <button type="button" className="text-cyan-300 underline" onClick={() => void change(() => solarGrant(account.uid))}>
                    {t('solar_accounts_add')}
                  </button>
                )}
              </li>
            ))}
          </ul>
          <form
            className="flex gap-1"
            onSubmit={(event) => {
              event.preventDefault();
              if (uid.trim()) void change(() => solarGrant(uid.trim())).then(() => setUid(''));
            }}
          >
            <input
              value={uid}
              onChange={(event) => setUid(event.target.value)}
              maxLength={64}
              placeholder={t('solar_accounts_user')}
              aria-label={t('solar_accounts_user')}
              className="min-w-0 flex-1 rounded bg-slate-900 border border-slate-700 px-2 py-1 text-[11px] text-slate-100"
            />
            <button type="submit" className="rounded bg-cyan-700 px-2 text-[11px] text-white">{t('solar_accounts_add')}</button>
          </form>
          {failed && <p role="alert" className="text-[11px] text-red-300">{t('solar_accounts_failed')}</p>}
        </div>
      )}
    </div>
  );
};
