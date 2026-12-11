import React, { useMemo, useState } from 'react';
import { Check, X } from 'lucide-react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { AppFrame, Btn, Empty, List, Loading, Panel, Pill, Row, Stat, StatRow, Unreachable, formatTime } from '../shared/kit';
import { useAction, useResource } from '../shared/useResource';
import { decide, listUrl } from './api';
import { FILTERS, matches, preview, tone } from './filters';
import { ItemList, StatusFilter } from './types';

const PREVIEW = 700;

export const View: React.FC = () => {
  const { t, lang } = useScopedI18n('core_apps/outbound_approvals');
  const list = useResource<ItemList>(listUrl(), 8000);
  const { busy, run } = useAction(list.reload);
  const [filter, setFilter] = useState<StatusFilter>('pending');
  const items = list.data?.items ?? [];
  const counts = useMemo(() => Object.fromEntries(FILTERS.map((option) => [option, items.filter((item) => matches(item, option)).length])), [items]);
  const shown = useMemo(() => items.filter((item) => matches(item, filter)), [items, filter]);

  if (list.loading && !list.data) {
    return <Loading label={t('loading')} />;
  }
  if (!list.data) {
    return <Unreachable label={t(list.error ? 'unreachable' : 'loading')} />;
  }

  return (
    <AppFrame title={t('title')} description={t('description')} onReload={list.reload}>
      <StatRow>
        <Stat label={t('filter_pending')} value={counts.pending ?? 0} tone="amber" />
        <Stat label={t('filter_done')} value={counts.done ?? 0} tone="emerald" />
        <Stat label={t('filter_closed')} value={counts.closed ?? 0} tone="rose" />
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
                      <Btn tone="emerald" busy={busy} title={t('approve')} onClick={() => void run(() => decide(item.id, true), 'approvals_decide_failed')}>
                        <Check className="h-3.5 w-3.5" aria-hidden="true" />
                      </Btn>
                      <Btn tone="rose" busy={busy} title={t('reject')} onClick={() => void run(() => decide(item.id, false), 'approvals_decide_failed')}>
                        <X className="h-3.5 w-3.5" aria-hidden="true" />
                      </Btn>
                    </>
                  ) : null
                }
              >
                <div className="flex flex-wrap items-center gap-2">
                  <b className="text-sm">{item.summary}</b>
                  <Pill tone="slate">{t(`channel_${item.channel}`)}</Pill>
                  <Pill tone={tone(item.status)}>{t(`status_${item.status}`)}</Pill>
                  <span className="break-all text-xs text-slate-600">{item.target}</span>
                  <span className="text-xs text-slate-500">{formatTime(Date.parse(item.created_at) / 1000, lang)}</span>
                </div>
                {preview(item.payload, PREVIEW) ? (
                  <pre className="mt-1 max-h-40 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-slate-100 p-2 font-mono text-[11px] text-slate-700">{preview(item.payload, PREVIEW)}</pre>
                ) : null}
                {item.status === 'pending' ? <p className="mt-1 text-[11px] text-slate-500">{t('expires', { time: formatTime(Date.parse(item.expires_at) / 1000, lang) })}</p> : null}
                {item.result?.reason ? <p className="mt-1 text-[11px] text-rose-700">{t('reason', { code: String(item.result.reason) })}</p> : null}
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
