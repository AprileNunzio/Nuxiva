import React, { useEffect, useMemo, useState } from 'react';
import { ArrowDown, ArrowUp, KeyRound, Plus, Trash2 } from 'lucide-react';
import { Empty, Pill, inputClass } from '../../shared/kit';
import {
  deleteProviderSecret,
  providersUrl,
  selectAnatomyAlgorithm,
  setFallbackChain,
  setProviderNetwork,
  setProviderParams,
  setProviderSecret
} from '../api';
import { WidgetSitesPanel } from './WidgetSitesPanel';
import { AnatomyAlgorithm, AnatomyNetworkAccess, AnatomyParamSpec, AnatomyProviders, AnatomySlot, AnatomySnapshot } from '../types';

interface ProvidersTabProps {
  readonly anatomy: AnatomySnapshot;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
  readonly onUpdated: (next: AnatomySnapshot) => void;
}

type ParamValue = string | number | boolean;

const buttonClass =
  'inline-flex items-center gap-1 rounded-lg border border-slate-300 bg-white px-2 py-1 text-xs font-medium text-slate-800 hover:border-cyan-500 disabled:opacity-40';

const ParamField: React.FC<{
  readonly name: string;
  readonly spec: AnatomyParamSpec;
  readonly value: ParamValue;
  readonly onChange: (value: ParamValue) => void;
}> = ({ name, spec, value, onChange }) => {
  if (spec.type === 'bool') {
    return (
      <label className="flex items-center gap-2 text-xs">
        <input type="checkbox" checked={value === true} onChange={(event) => onChange(event.target.checked)} />
        <span>{spec.label || name}</span>
      </label>
    );
  }
  if (spec.type === 'str' && spec.choices && spec.choices.length > 0) {
    return (
      <label className="flex flex-col gap-1 text-xs">
        <span>{spec.label || name}</span>
        <select className={inputClass} value={String(value)} onChange={(event) => onChange(event.target.value)}>
          {spec.choices.map((choice) => (
            <option key={choice} value={choice}>
              {choice}
            </option>
          ))}
        </select>
      </label>
    );
  }
  const numeric = spec.type === 'int' || spec.type === 'float';
  return (
    <label className="flex flex-col gap-1 text-xs">
      <span>{spec.label || name}</span>
      <input
        className={inputClass}
        type={numeric ? 'number' : 'text'}
        min={spec.min}
        max={spec.max}
        step={spec.type === 'int' ? 1 : 'any'}
        value={String(value)}
        onChange={(event) => {
          const raw = event.target.value;
          if (!numeric) {
            onChange(raw);
          } else if (raw !== '' && Number.isFinite(Number(raw))) {
            onChange(Number(raw));
          }
        }}
      />
    </label>
  );
};

const ProviderConfig: React.FC<{
  readonly slot: AnatomySlot;
  readonly algo: AnatomyAlgorithm;
  readonly secretsSet: readonly string[];
  readonly network: AnatomyNetworkAccess | undefined;
  readonly t: ProvidersTabProps['t'];
  readonly onUpdated: (next: AnatomySnapshot) => void;
  readonly onSecretsChanged: (names: readonly string[]) => void;
  readonly onNetworkChanged: (access: AnatomyNetworkAccess) => void;
  readonly onError: (message: string | null) => void;
}> = ({ slot, algo, secretsSet, network, t, onUpdated, onSecretsChanged, onNetworkChanged, onError }) => {
  const stored = slot.params[algo.id] ?? {};
  const [values, setValues] = useState<Record<string, ParamValue>>({ ...stored });
  const [secretInputs, setSecretInputs] = useState<Record<string, string>>({});
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [approvedHosts, setApprovedHosts] = useState<readonly string[]>(network?.approved ?? []);

  useEffect(() => {
    setApprovedHosts(network?.approved ?? []);
  }, [network]);

  useEffect(() => {
    setValues({ ...(slot.params[algo.id] ?? {}) });
  }, [slot.params, algo.id]);

  const run = async (action: () => Promise<void>) => {
    try {
      setBusy(true);
      onError(null);
      await action();
    } catch (err: any) {
      onError(err?.message || t('anatomy_error'));
    } finally {
      setBusy(false);
    }
  };

  const paramNames = Object.keys(algo.config.params);

  return (
    <div className="flex flex-col gap-3 rounded-xl border border-slate-200 bg-white p-3">
      <div className="text-xs font-semibold text-slate-900">{algo.name}</div>
      {paramNames.length > 0 ? (
        <div className="flex flex-col gap-2">
          <div className="text-xs font-medium text-slate-600">{t('providers_params')}</div>
          <div className="flex flex-col gap-2">
            {paramNames.map((name) => (
              <ParamField
                key={name}
                name={name}
                spec={algo.config.params[name]}
                value={values[name] ?? algo.config.params[name].default}
                onChange={(value) => setValues((current) => ({ ...current, [name]: value }))}
              />
            ))}
          </div>
          <div>
            <button
              type="button"
              className={buttonClass}
              disabled={busy}
              onClick={() => run(async () => onUpdated(await setProviderParams(slot.slot, algo.id, values)))}
            >
              {t('providers_save')}
            </button>
          </div>
        </div>
      ) : null}
      {algo.config.secrets.length > 0 || network ? (
        <label className="flex flex-col gap-1 text-xs">
          <span>{t('providers_admin_password')}</span>
          <input className={inputClass} type="password" autoComplete="current-password" value={password} onChange={(event) => setPassword(event.target.value)} />
        </label>
      ) : null}
      {network ? (
        <div className="flex flex-col gap-2">
          <div className="text-xs font-medium text-slate-600">{t('providers_network')}</div>
          <div className="text-[11px] text-slate-500">{t('providers_network_hint')}</div>
          {network.declared.map((host) => (
            <label key={host} className="flex items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={approvedHosts.includes(host)}
                onChange={(event) =>
                  setApprovedHosts((current) => (event.target.checked ? [...current, host] : current.filter((h) => h !== host)))
                }
              />
              <span className="font-mono">{host}</span>
            </label>
          ))}
          <div>
            <button
              type="button"
              className={buttonClass}
              disabled={busy || !password}
              onClick={() =>
                run(async () => {
                  const res = await setProviderNetwork(slot.slot, algo.id, approvedHosts, password);
                  onNetworkChanged(res);
                })
              }
            >
              {t('providers_network_save')}
            </button>
          </div>
        </div>
      ) : null}
      {algo.config.secrets.length > 0 ? (
        <div className="flex flex-col gap-2">
          <div className="flex items-center gap-1 text-xs font-medium text-slate-600">
            <KeyRound className="h-3.5 w-3.5" aria-hidden="true" />
            {t('providers_secrets')}
          </div>
          {algo.config.secrets.map((name) => {
            const isSet = secretsSet.includes(name);
            return (
              <div key={name} className="flex flex-wrap items-end gap-2">
                <label className="flex min-w-[10rem] flex-1 flex-col gap-1 text-xs">
                  <span className="flex items-center gap-2">
                    {name}
                    <Pill tone={isSet ? 'emerald' : 'slate'}>{isSet ? t('providers_secret_set') : t('providers_secret_unset')}</Pill>
                  </span>
                  <input
                    className={inputClass}
                    type="password"
                    autoComplete="off"
                    value={secretInputs[name] ?? ''}
                    onChange={(event) => setSecretInputs((current) => ({ ...current, [name]: event.target.value }))}
                  />
                </label>
                <button
                  type="button"
                  className={buttonClass}
                  disabled={busy || !password || !(secretInputs[name] ?? '')}
                  onClick={() =>
                    run(async () => {
                      const res = await setProviderSecret(slot.slot, algo.id, name, secretInputs[name] ?? '', password);
                      setSecretInputs((current) => ({ ...current, [name]: '' }));
                      onSecretsChanged(res.secrets_set);
                    })
                  }
                >
                  {t('providers_secret_save')}
                </button>
                <button
                  type="button"
                  className={buttonClass}
                  disabled={busy || !password || !isSet}
                  onClick={() =>
                    run(async () => {
                      const res = await deleteProviderSecret(slot.slot, algo.id, name, password);
                      onSecretsChanged(res.secrets_set);
                    })
                  }
                >
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                  {t('providers_secret_delete')}
                </button>
              </div>
            );
          })}
        </div>
      ) : null}
    </div>
  );
};

export const ProvidersTab: React.FC<ProvidersTabProps> = ({ anatomy, t, onUpdated }) => {
  const slots = useMemo(() => anatomy.slots.filter((s) => s.algorithms.length > 0), [anatomy.slots]);
  const [slotId, setSlotId] = useState(slots[0]?.slot ?? '');
  const [secrets, setSecrets] = useState<Record<string, readonly string[]>>({});
  const [networks, setNetworks] = useState<Record<string, AnatomyNetworkAccess>>({});
  const [adding, setAdding] = useState('');
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    fetch(providersUrl, { credentials: 'same-origin', cache: 'no-store' })
      .then((res) => (res.ok ? (res.json() as Promise<AnatomyProviders>) : null))
      .then((data) => {
        if (data && !cancelled) {
          setSecrets({ ...data.secrets_set });
          setNetworks({ ...data.network });
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const slot = slots.find((s) => s.slot === slotId) ?? slots[0];
  if (!slot) {
    return <Empty>{t('providers_none')}</Empty>;
  }

  const byId = new Map(slot.algorithms.map((a) => [a.id, a] as const));
  const candidates = slot.algorithms.filter((a) => a.id !== slot.active_algorithm && !slot.fallback_chain.includes(a.id));
  const configurable = slot.effective_chain
    .map((id) => byId.get(id))
    .filter((a): a is AnatomyAlgorithm => !!a && (Object.keys(a.config.params).length > 0 || a.config.secrets.length > 0 || !!networks[`${slot.slot}/${a.id}`]));

  const run = async (action: () => Promise<AnatomySnapshot>) => {
    try {
      setBusy(true);
      setErrorMsg(null);
      onUpdated(await action());
    } catch (err: any) {
      setErrorMsg(err?.message || t('anatomy_error'));
    } finally {
      setBusy(false);
    }
  };

  const move = (index: number, delta: number) => {
    const next = [...slot.fallback_chain];
    const target = index + delta;
    if (target < 0 || target >= next.length) return;
    [next[index], next[target]] = [next[target], next[index]];
    void run(() => setFallbackChain(slot.slot, next));
  };

  return (
    <div className="flex flex-col gap-4">
      <label className="flex flex-col gap-1 text-xs font-medium text-slate-700">
        <span>{t('providers_slot')}</span>
        <select className={inputClass} value={slot.slot} onChange={(event) => setSlotId(event.target.value)}>
          {slots.map((s) => (
            <option key={s.slot} value={s.slot}>
              {s.slot}
            </option>
          ))}
        </select>
      </label>

      {errorMsg ? <div className="rounded-xl border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-800">{errorMsg}</div> : null}

      <label className="flex flex-col gap-1 text-xs font-medium text-slate-700">
        <span>{t('providers_primary')}</span>
        <select
          className={inputClass}
          disabled={busy}
          value={slot.active_algorithm}
          onChange={(event) => void run(() => selectAnatomyAlgorithm(slot.slot, event.target.value))}
        >
          {slot.algorithms.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
              {a.id === slot.default_algorithm ? ` (${t('providers_default')})` : ''}
            </option>
          ))}
        </select>
      </label>

      <div className="flex flex-col gap-2">
        <div className="text-xs font-medium text-slate-700">{t('providers_fallbacks')}</div>
        {slot.fallback_chain.length === 0 ? <div className="text-xs text-slate-500">{t('providers_no_fallbacks')}</div> : null}
        <ol className="flex flex-col gap-1">
          {slot.fallback_chain.map((id, index) => (
            <li key={id} className="flex items-center justify-between gap-2 rounded-lg border border-slate-200 bg-white px-2 py-1 text-xs">
              <span>
                {index + 1}. {byId.get(id)?.name ?? id}
              </span>
              <span className="flex gap-1">
                <button type="button" className={buttonClass} disabled={busy || index === 0} aria-label={t('providers_move_up')} onClick={() => move(index, -1)}>
                  <ArrowUp className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className={buttonClass}
                  disabled={busy || index === slot.fallback_chain.length - 1}
                  aria-label={t('providers_move_down')}
                  onClick={() => move(index, 1)}
                >
                  <ArrowDown className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className={buttonClass}
                  disabled={busy}
                  aria-label={t('providers_remove')}
                  onClick={() => void run(() => setFallbackChain(slot.slot, slot.fallback_chain.filter((x) => x !== id)))}
                >
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </span>
            </li>
          ))}
        </ol>
        {candidates.length > 0 ? (
          <div className="flex items-center gap-2">
            <select className={inputClass} value={adding} onChange={(event) => setAdding(event.target.value)}>
              <option value="">{t('providers_pick')}</option>
              {candidates.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </select>
            <button
              type="button"
              className={buttonClass}
              disabled={busy || !adding}
              onClick={() => {
                const chosen = adding;
                setAdding('');
                void run(() => setFallbackChain(slot.slot, [...slot.fallback_chain, chosen]));
              }}
            >
              <Plus className="h-3.5 w-3.5" aria-hidden="true" />
              {t('providers_add')}
            </button>
          </div>
        ) : null}
        <div className="text-[11px] text-slate-500">
          {t('providers_order')}: {slot.effective_chain.map((id) => byId.get(id)?.name ?? id).join(' → ')}
        </div>
      </div>

      {configurable.map((algo) => (
        <ProviderConfig
          key={`${slot.slot}/${algo.id}`}
          slot={slot}
          algo={algo}
          secretsSet={secrets[`${slot.slot}/${algo.id}`] ?? []}
          network={networks[`${slot.slot}/${algo.id}`]}
          t={t}
          onUpdated={onUpdated}
          onSecretsChanged={(names) => setSecrets((current) => ({ ...current, [`${slot.slot}/${algo.id}`]: names }))}
          onNetworkChanged={(access) => setNetworks((current) => ({ ...current, [`${slot.slot}/${algo.id}`]: access }))}
          onError={setErrorMsg}
        />
      ))}
      <WidgetSitesPanel t={t} onError={setErrorMsg} />
    </div>
  );
};
