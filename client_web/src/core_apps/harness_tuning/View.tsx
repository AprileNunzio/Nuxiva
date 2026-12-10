import React, { useMemo, useState } from 'react';
import { Check, DownloadCloud, X } from 'lucide-react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { AppFrame, Btn, Empty, List, Loading, Panel, Pill, Row, Stat, StatRow, Unreachable, formatTime } from '../shared/kit';
import { useAction, useResource } from '../shared/useResource';
import { decide, ingest, listUrl } from './api';
import { HarnessItem, ItemList, StatusFilter } from './types';

const FILTERS: readonly StatusFilter[] = ['pending', 'approved', 'rejected', 'all'];
const LOCKED = new Set(['guardrails', 'scripts', 'plugins']);
const PREVIEW = 600;

const tone = (status: HarnessItem['status']) => (status === 'approved' ? 'emerald' : status === 'rejected' ? 'rose' : 'amber');

export const View: React.FC = () => {
  const { t, lang } = useScopedI18n('core_apps/harness_tuning');
  const list = useResource<ItemList>(listUrl(), 8000);
  const { busy, run } = useAction(list.reload);
  const [filter, setFilter] = useState<StatusFilter>('pending');
  const items = list.data?.items ?? [];
  const counts = useMemo(
    () => ({
      pending: items.filter((item) => item.status === 'pending').length,
      approved: items.filter((item) => item.status === 'approved').length,
      rejected: items.filter((item) => item.status === 'rejected').length,
    }),
    [items],
  );
  const shown = useMemo(() => items.filter((item) => filter === 'all' || item.status === filter), [items, filter]);

  if (list.loading && !list.data) {
    return <Loading label={t('loading')} />;
  }
  if (!list.data) {
    return <Unreachable label={t(list.error ? 'unreachable' : 'loading')} />;
  }

  return (
    <AppFrame
      title={t('title')}
      description={t('description')}
      onReload={list.reload}
      actions={
        <Btn busy={busy} onClick={() => void run(ingest, 'harness_ingest_failed')}>
          <DownloadCloud className="h-3.5 w-3.5" aria-hidden="true" />
          {t('ingest')}
        </Btn>
      }
    >
      <StatRow>
        <Stat label={t('stat_pending')} value={counts.pending} tone="amber" />
        <Stat label={t('stat_approved')} value={counts.approved} tone="emerald" />
        <Stat label={t('stat_rejected')} value={counts.rejected} tone="rose" />
      </StatRow>
      <div className="flex flex-wrap gap-2" role="tablist">
        {FILTERS.map((option) => (
          <button
            key={option}
            type="button"
            role="tab"
            aria-selected={filter === option}
            onClick={() => setFilter(option)}
            className={`rounded-full border px-3 py-1 text-xs ${filter === option ? 'border-cyan-500 font-bold' : 'border-slate-300'}`}
          >
            {t(`filter_${option}`)}
          </button>
        ))}
      </div>
      <Panel title={t('list_title')}>
        {shown.length === 0 ? (
          <Empty>{t('empty')}</Empty>
        ) : (
          <List>
            {shown.map((item) => (
              <Row
                key={item.id}
                actions={
                  item.status === 'pending' ? (
                    <>
                      <Btn tone="emerald" busy={busy} title={t('approve')} onClick={() => void run(() => decide(item.id, true), 'harness_decide_failed')}>
                        <Check className="h-3.5 w-3.5" aria-hidden="true" />
                      </Btn>
                      <Btn tone="rose" busy={busy} title={t('reject')} onClick={() => void run(() => decide(item.id, false), 'harness_decide_failed')}>
                        <X className="h-3.5 w-3.5" aria-hidden="true" />
                      </Btn>
                    </>
                  ) : null
                }
              >
                <div className="flex flex-wrap items-center gap-2">
                  <b className="text-sm">{item.name}</b>
                  <Pill tone="slate">{item.component}</Pill>
                  <Pill tone={item.op === 'set' ? 'cyan' : 'purple'}>{t(`op_${item.op}`)}</Pill>
                  <Pill tone={tone(item.status)}>{t(`filter_${item.status}`)}</Pill>
                  {LOCKED.has(item.component) ? <Pill tone="amber">{t('locked')}</Pill> : null}
                  <span className="text-xs text-slate-600">{item.domain}</span>
                  <span className="text-xs text-slate-500">{formatTime(Date.parse(item.created_at) / 1000, lang)}</span>
                </div>
                {item.rationale ? (
                  <p className="mt-1 text-xs text-slate-600">
                    {t('rationale')}: {item.rationale}
                  </p>
                ) : null}
                {item.content ? <pre className="mt-1 max-h-40 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-slate-100 p-2 font-mono text-[11px] text-slate-700">{item.content.slice(0, PREVIEW)}</pre> : null}
                {item.decided_by ? <p className="mt-1 text-[11px] text-slate-500">{t('decided_by', { name: item.decided_by })}</p> : null}
              </Row>
            ))}
          </List>
        )}
      </Panel>
    </AppFrame>
  );
};

export default View;
