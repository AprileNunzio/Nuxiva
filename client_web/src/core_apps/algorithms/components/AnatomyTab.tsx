import React, { useMemo, useRef, useState } from 'react';
import { CheckCircle2, Cpu, FlaskConical, RefreshCw, RotateCcw, Search, Sparkles, Store, Upload } from 'lucide-react';
import { Empty, OSFilterTabs, Pill, inputClass } from '../../shared/kit';
import {
  applyAnatomyAutofit,
  installNxpkgPackage,
  rescanAnatomy,
  selectAnatomyAlgorithm,
  selectAnatomyProfile,
  testAnatomyAlgorithm
} from '../api';
import { AnatomyAlgorithm, AnatomyConformanceReport, AnatomySlot, AnatomySnapshot } from '../types';

interface AnatomyTabProps {
  readonly anatomy: AnatomySnapshot;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
  readonly onUpdated: (next: AnatomySnapshot) => void;
}

export const AnatomyTab: React.FC<AnatomyTabProps> = ({ anatomy, t, onUpdated }) => {
  const [domain, setDomain] = useState('all');
  const [query, setQuery] = useState('');
  const [busySlot, setBusySlot] = useState<string | null>(null);
  const [scanning, setScanning] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<Record<string, AnatomyConformanceReport>>({});
  const fileRef = useRef<HTMLInputElement | null>(null);
  const [pendingFile, setPendingFile] = useState<File | null>(null);
  const [installPassword, setInstallPassword] = useState('');
  const [allowUntrusted, setAllowUntrusted] = useState(false);

  const activeDomains = useMemo(() => {
    const used = new Set(anatomy.slots.map((s) => s.domain));
    return anatomy.domains.filter((d) => used.has(d.id));
  }, [anatomy.domains, anatomy.slots]);

  const filteredSlots = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return anatomy.slots.filter((slot) => {
      if (domain !== 'all' && slot.domain !== domain) return false;
      if (!needle) return true;
      const hay = [
        slot.slot,
        slot.domain,
        slot.subdomain,
        slot.capability,
        ...slot.algorithms.map((a) => `${a.id} ${a.name} ${a.author} ${a.description}`)
      ]
        .join(' ')
        .toLowerCase();
      return hay.includes(needle);
    });
  }, [anatomy.slots, domain, query]);

  const handleRescan = async () => {
    try {
      setScanning(true);
      setErrorMsg(null);
      onUpdated(await rescanAnatomy());
    } catch {
      setErrorMsg(t('anatomy_error'));
    } finally {
      setScanning(false);
    }
  };

  const handleAutofit = async () => {
    try {
      setScanning(true);
      setErrorMsg(null);
      const res = await applyAnatomyAutofit(false);
      onUpdated(res.snapshot);
    } catch {
      setErrorMsg(t('anatomy_error'));
    } finally {
      setScanning(false);
    }
  };

  const handleInstallFile = (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file) return;
    setErrorMsg(null);
    setPendingFile(file);
    setInstallPassword('');
    setAllowUntrusted(false);
  };

  const cancelInstall = () => {
    setPendingFile(null);
    setInstallPassword('');
    setAllowUntrusted(false);
  };

  const confirmInstall = async () => {
    if (!pendingFile || !installPassword) return;
    try {
      setScanning(true);
      setErrorMsg(null);
      const res = await installNxpkgPackage(pendingFile, installPassword, { allowUntrusted });
      cancelInstall();
      onUpdated(res.snapshot);
    } catch (err: any) {
      setErrorMsg(err?.message || t('anatomy_error'));
    } finally {
      setScanning(false);
    }
  };

  const handleSelect = async (slot: string, algorithmId: string) => {
    try {
      setBusySlot(slot);
      setErrorMsg(null);
      onUpdated(await selectAnatomyAlgorithm(slot, algorithmId));
    } catch {
      setErrorMsg(t('anatomy_error'));
    } finally {
      setBusySlot(null);
    }
  };

  const handleProfile = async (profileId: string) => {
    try {
      setScanning(true);
      setErrorMsg(null);
      onUpdated(await selectAnatomyProfile(profileId, false));
    } catch {
      setErrorMsg(t('anatomy_error'));
    } finally {
      setScanning(false);
    }
  };

  const handleTest = async (slot: string, algorithmId: string) => {
    try {
      setBusySlot(slot);
      setErrorMsg(null);
      const report = await testAnatomyAlgorithm(slot, algorithmId);
      setTestResults((prev) => ({ ...prev, [`${slot}:${algorithmId}`]: report }));
    } catch {
      setErrorMsg(t('anatomy_error'));
    } finally {
      setBusySlot(null);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white px-4 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-xs font-semibold uppercase tracking-wide text-slate-600">{t('anatomy_profile')}:</span>
          {anatomy.profiles.map((p) => (
            <button
              key={p.id}
              type="button"
              disabled={scanning}
              onClick={() => handleProfile(p.id)}
              className={`rounded-lg border px-3 py-1 text-xs font-medium transition ${
                anatomy.active_profile === p.id
                  ? 'border-cyan-500 bg-cyan-50 text-cyan-900'
                  : 'border-slate-200 bg-slate-50 text-slate-700 hover:border-slate-400'
              }`}
            >
              {p.name}
            </button>
          ))}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <input ref={fileRef} type="file" accept=".nxpkg,.zip" className="hidden" onChange={handleInstallFile} />
          <button
            type="button"
            disabled={scanning}
            onClick={() => fileRef.current?.click()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-300 bg-cyan-50 px-3 py-1.5 text-xs font-medium text-cyan-900 hover:border-cyan-500 disabled:opacity-50"
          >
            <Upload className="h-3.5 w-3.5" aria-hidden="true" />
            {t('anatomy_install_nxpkg')}
          </button>
          <button
            type="button"
            disabled={scanning}
            onClick={handleAutofit}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:border-cyan-500 hover:text-cyan-800 disabled:opacity-50"
          >
            <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
            {t('anatomy_autofit')}
          </button>
          <button
            type="button"
            disabled={scanning}
            onClick={handleRescan}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:border-cyan-500 hover:text-cyan-800 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${scanning ? 'animate-spin' : ''}`} aria-hidden="true" />
            {t('anatomy_rescan')}
          </button>
        </div>
      </div>

      {pendingFile ? (
        <form
          className="flex flex-col gap-2 rounded-xl border border-amber-200 bg-amber-50 px-3 py-3 text-xs text-amber-900"
          onSubmit={(event) => {
            event.preventDefault();
            void confirmInstall();
          }}
        >
          <div className="font-medium">{pendingFile.name}</div>
          <label className="flex flex-col gap-1">
            <span>{t('anatomy_install_password')}</span>
            <input
              type="password"
              autoComplete="current-password"
              value={installPassword}
              onChange={(event) => setInstallPassword(event.target.value)}
              className={inputClass}
            />
          </label>
          <label className="flex items-start gap-2">
            <input type="checkbox" checked={allowUntrusted} onChange={(event) => setAllowUntrusted(event.target.checked)} />
            <span>{t('anatomy_install_untrusted')}</span>
          </label>
          <div className="flex gap-2">
            <button
              type="submit"
              disabled={scanning || !installPassword}
              className="rounded-lg border border-cyan-300 bg-cyan-50 px-3 py-1.5 font-medium text-cyan-900 disabled:opacity-50"
            >
              {t('anatomy_install_confirm')}
            </button>
            <button type="button" onClick={cancelInstall} className="rounded-lg border border-slate-300 bg-white px-3 py-1.5 font-medium text-slate-800">
              {t('anatomy_install_cancel')}
            </button>
          </div>
        </form>
      ) : null}

      {errorMsg ? (
        <div className="rounded-xl border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-800">{errorMsg}</div>
      ) : null}

      <div className="flex flex-wrap items-center justify-between gap-3">
        <OSFilterTabs
          ariaLabel={t('tab_anatomy')}
          selected={domain}
          onSelect={setDomain}
          options={[
            { id: 'all', label: t('kind_all'), count: anatomy.slots.length },
            ...activeDomains.map((d) => ({
              id: d.id,
              label: d.label_en,
              count: anatomy.slots.filter((s) => s.domain === d.id).length
            }))
          ]}
        />
        <div className="relative min-w-[220px] flex-1 max-w-sm">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500" aria-hidden="true" />
          <input
            className={`${inputClass} pl-9`}
            value={query}
            placeholder={t('anatomy_search')}
            aria-label={t('anatomy_search')}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
      </div>

      {filteredSlots.length === 0 ? (
        <Empty>{t('empty')}</Empty>
      ) : (
        <div className="grid gap-4 cq-xl:grid-cols-2">
          {filteredSlots.map((slot: AnatomySlot) => (
            <section key={slot.slot} className="flex flex-col gap-3 rounded-xl border border-slate-200 bg-white p-4">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                  <div className="flex flex-wrap items-center gap-1.5 text-xs text-slate-500">
                    <span>{slot.domain}</span>
                    {slot.subdomain ? <span>/ {slot.subdomain}</span> : null}
                  </div>
                  <h3 className="text-sm font-semibold text-slate-900">{slot.capability}</h3>
                </div>
                <div className="flex items-center gap-2">
                  {slot.is_custom ? (
                    <>
                      <Pill tone="cyan">{t('anatomy_custom')}</Pill>
                      <button
                        type="button"
                        disabled={busySlot === slot.slot}
                        onClick={() => handleSelect(slot.slot, 'default')}
                        className="inline-flex items-center gap-1 rounded-lg border border-slate-200 px-2 py-1 text-xs text-slate-700 hover:border-slate-400"
                      >
                        <RotateCcw className="h-3 w-3" aria-hidden="true" />
                        {t('anatomy_reset')}
                      </button>
                    </>
                  ) : (
                    <Pill tone="emerald">{t('anatomy_default')}</Pill>
                  )}
                </div>
              </div>

              <div className="flex flex-col gap-2">
                {slot.algorithms.map((algo: AnatomyAlgorithm) => {
                  const isActive = algo.id === slot.active_algorithm;
                  const report = testResults[`${slot.slot}:${algo.id}`];
                  return (
                    <div
                      key={algo.id}
                      className={`flex w-full items-start justify-between gap-2 rounded-lg border px-3 py-2 transition ${
                        isActive ? 'border-cyan-400 bg-cyan-50/70' : 'border-slate-200 bg-slate-50/40 hover:border-slate-400'
                      }`}
                    >
                      <button
                        type="button"
                        disabled={busySlot === slot.slot}
                        onClick={() => handleSelect(slot.slot, algo.id)}
                        aria-pressed={isActive}
                        className="min-w-0 flex-1 text-left"
                      >
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="text-sm font-medium text-slate-900">{algo.name}</span>
                          <code className="rounded bg-slate-100 px-1.5 py-0.5 text-[11px] text-slate-600">{algo.id}</code>
                          {algo.is_default ? <Pill>{t('anatomy_default')}</Pill> : null}
                          {algo.source === 'store' ? (
                            <Pill tone="cyan">
                              <span className="inline-flex items-center gap-1">
                                <Store className="h-3 w-3" aria-hidden="true" />
                                Store
                              </span>
                            </Pill>
                          ) : null}
                          {report ? (
                            <Pill tone={report.passed ? 'emerald' : 'rose'}>
                              {report.passed ? `OK · ${report.avg_latency_ms}ms` : 'FAIL'}
                            </Pill>
                          ) : null}
                        </div>
                        {algo.description ? <p className="mt-0.5 text-xs text-slate-600">{algo.description}</p> : null}
                        <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-slate-500">
                          <span>{algo.author}</span>
                          <span>v{algo.version}</span>
                          <span>{algo.language}</span>
                          {algo.requirements.ram_mb > 0 ? (
                            <span className="inline-flex items-center gap-0.5">
                              <Cpu className="h-3 w-3" aria-hidden="true" />
                              {algo.requirements.ram_mb} MB
                            </span>
                          ) : null}
                        </div>
                      </button>
                      <div className="flex shrink-0 items-center gap-2 pt-0.5">
                        <button
                          type="button"
                          disabled={busySlot === slot.slot}
                          onClick={() => handleTest(slot.slot, algo.id)}
                          title={t('anatomy_test')}
                          className="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1 text-[11px] text-slate-700 hover:border-cyan-400"
                        >
                          <FlaskConical className="h-3 w-3" aria-hidden="true" />
                          {t('anatomy_test')}
                        </button>
                        {isActive ? (
                          <CheckCircle2 className="h-5 w-5 text-cyan-700" aria-label={t('on')} />
                        ) : (
                          <span className="inline-block h-5 w-5 rounded-full border border-slate-300" />
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      )}
    </div>
  );
};
