import React, { useEffect, useState } from 'react';
import { Pill, inputClass } from '../../shared/kit';
import { egressUrl, setEgressApproval } from '../api';
import { AnatomyNetworkAccess, EgressOwners } from '../types';

interface WidgetSitesPanelProps {
  readonly t: (key: string, params?: Record<string, string | number>) => string;
  readonly onError: (message: string | null) => void;
}

const buttonClass =
  'inline-flex items-center gap-1 rounded-lg border border-slate-300 bg-white px-2 py-1 text-xs font-medium text-slate-800 hover:border-cyan-500 disabled:opacity-40';

const OwnerRow: React.FC<{
  readonly owner: string;
  readonly access: AnatomyNetworkAccess;
  readonly password: string;
  readonly t: WidgetSitesPanelProps['t'];
  readonly onSaved: (owner: string, access: AnatomyNetworkAccess) => void;
  readonly onError: WidgetSitesPanelProps['onError'];
}> = ({ owner, access, password, t, onSaved, onError }) => {
  const [hosts, setHosts] = useState<readonly string[]>(access.approved);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setHosts(access.approved);
  }, [access]);

  const save = async () => {
    setBusy(true);
    onError(null);
    try {
      const res = await setEgressApproval(owner, hosts, password);
      onSaved(owner, { declared: res.declared, approved: res.approved });
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex flex-col gap-2 rounded-xl border border-slate-200 bg-white p-3">
      <div className="flex flex-wrap items-center gap-2 text-sm font-medium text-slate-800">
        <span className="font-mono">{owner}</span>
        <Pill tone={access.approved.length > 0 ? 'emerald' : 'slate'}>{`${access.approved.length}/${access.declared.length}`}</Pill>
      </div>
      {access.declared.map((host) => (
        <label key={host} className="flex items-center gap-2 text-xs">
          <input
            type="checkbox"
            checked={hosts.includes(host)}
            onChange={(event) => setHosts((current) => (event.target.checked ? [...current, host] : current.filter((h) => h !== host)))}
          />
          <span className="font-mono">{host}</span>
        </label>
      ))}
      <div>
        <button type="button" className={buttonClass} disabled={busy || !password} onClick={() => void save()}>
          {t('providers_network_save')}
        </button>
      </div>
    </div>
  );
};

export const WidgetSitesPanel: React.FC<WidgetSitesPanelProps> = ({ t, onError }) => {
  const [owners, setOwners] = useState<EgressOwners>({});
  const [password, setPassword] = useState('');

  useEffect(() => {
    const controller = new AbortController();
    fetch(egressUrl, { credentials: 'same-origin', cache: 'no-store', signal: controller.signal })
      .then((res) => (res.ok ? (res.json() as Promise<{ owners: EgressOwners }>) : null))
      .then((data) => {
        if (data) setOwners({ ...data.owners });
      })
      .catch(() => undefined);
    return () => controller.abort();
  }, []);

  const entries = Object.entries(owners).filter(([owner]) => owner.startsWith('widget/'));

  return (
    <div className="flex flex-col gap-2">
      <div className="text-sm font-semibold text-slate-800">{t('widget_sites_title')}</div>
      <div className="text-[11px] text-slate-500">{t('widget_sites_hint')}</div>
      {entries.length === 0 ? (
        <div className="text-xs text-slate-500">{t('widget_sites_none')}</div>
      ) : (
        <>
          <label className="flex flex-col gap-1 text-xs">
            <span>{t('widget_sites_password')}</span>
            <input className={inputClass} type="password" autoComplete="current-password" value={password} onChange={(event) => setPassword(event.target.value)} />
          </label>
          {entries.map(([owner, access]) => (
            <OwnerRow
              key={owner}
              owner={owner}
              access={access}
              password={password}
              t={t}
              onError={onError}
              onSaved={(id, next) => setOwners((current) => ({ ...current, [id]: next }))}
            />
          ))}
        </>
      )}
    </div>
  );
};
