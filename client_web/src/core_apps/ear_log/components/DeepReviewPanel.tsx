import React from 'react';
import { DeepReviewFeed } from '../types';

interface Props {
  readonly feed: DeepReviewFeed | null;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

export const DeepReviewPanel: React.FC<Props> = ({ feed, t }) => {
  if (!feed) {
    return <p className="text-xs text-slate-500">{t('deep_review_empty')}</p>;
  }
  const avgPct = feed.summary.agreement !== null ? Math.round(feed.summary.agreement * 100) : null;

  return (
    <div className="grid gap-3">
      <div className="grid grid-cols-1 gap-2 cq-sm:grid-cols-3">
        <div className="rounded-lg border border-slate-200/80 bg-slate-50/70 px-3 py-2">
          <div className="text-[11px] text-slate-500">{t('deep_review_reviewed')}</div>
          <div className="mt-0.5 text-sm font-semibold text-slate-800">{feed.summary.reviewed}</div>
        </div>
        <div className="rounded-lg border border-slate-200/80 bg-slate-50/70 px-3 py-2">
          <div className="text-[11px] text-slate-500">{t('deep_review_pending')}</div>
          <div className="mt-0.5 text-sm font-semibold text-slate-800">{feed.summary.pending}</div>
        </div>
        <div className="rounded-lg border border-slate-200/80 bg-slate-50/70 px-3 py-2">
          <div className="text-[11px] text-slate-500">{t('deep_review_agreement')}</div>
          <div className="mt-0.5 text-sm font-semibold text-slate-800">
            {avgPct !== null ? `${avgPct}%` : '—'}
          </div>
        </div>
      </div>

      {feed.reviews.length === 0 ? (
        <p className="text-xs text-slate-500">{t('deep_review_empty')}</p>
      ) : (
        <div className="grid gap-2">
          {feed.reviews.slice(0, 6).map((item) => {
            const mp = item.multipass;
            const agr = item.agreement !== null ? Math.round(item.agreement * 100) : null;
            return (
              <div
                key={item.id}
                className="rounded-lg border border-slate-200/80 bg-white px-3 py-2.5 text-xs"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="font-medium text-slate-700">
                    {t('deep_review_source', { source: item.source })}
                  </span>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {mp?.winner ? (
                      <span className="rounded-full bg-emerald-100 px-2 py-0.5 text-[11px] font-medium text-emerald-800">
                        {t('deep_review_winner', { method: mp.winner })}
                      </span>
                    ) : null}
                    {agr !== null ? (
                      <span className="rounded-full bg-cyan-100 px-2 py-0.5 text-[11px] font-medium text-cyan-800">
                        {t('deep_review_match', { pct: agr })}
                      </span>
                    ) : null}
                    {item.tunedCount > 0 ? (
                      <span className="rounded-full bg-amber-100 px-2 py-0.5 text-[11px] font-medium text-amber-800">
                        {t('deep_review_autotuned', { count: item.tunedCount })}
                      </span>
                    ) : null}
                  </div>
                </div>
                {mp?.consensusText ? (
                  <p className="mt-1.5 line-clamp-2 text-slate-700">{mp.consensusText}</p>
                ) : null}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
