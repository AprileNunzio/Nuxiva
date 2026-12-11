import React from 'react';
import { Copy, Check, Server } from 'lucide-react';
import { ExplorerState } from './useExplorerView';

export const ExplorerSidebarFooter: React.FC<{ readonly s: ExplorerState }> = ({ s }) => {
  const { t, overview, copiedUnc, handleCopyUnc } = s;
  return (
    overview ? (
      <div className="flex flex-col gap-2 rounded-lg border border-slate-200/80 bg-white p-2.5 shadow-2xs">
        <div className="flex items-center justify-between text-xs font-semibold text-slate-800">
          <span className="flex items-center gap-1.5">
            <Server className="h-3.5 w-3.5 text-blue-600" />
            <span>{t('samba_smb')}</span>
          </span>
          <span
            className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-bold ${
              overview.active === 'active'
                ? 'bg-emerald-50 text-emerald-700 border border-emerald-200'
                : 'bg-amber-50 text-amber-700 border border-amber-200'
            }`}
          >
            <span className="h-1.5 w-1.5 rounded-full bg-current" />
            {overview.active === 'active' ? t('active') : overview.active}
          </span>
        </div>
        <div className="text-[11px] text-slate-500 font-mono truncate" title={overview.windows}>
          {overview.windows}
        </div>
        <button
          type="button"
          onClick={() => void handleCopyUnc(overview.windows)}
          className="inline-flex w-full items-center justify-center gap-1.5 rounded border border-slate-200 bg-slate-50 py-1 text-[11px] font-medium text-slate-700 hover:bg-slate-100 transition"
        >
          {copiedUnc ? <Check className="h-3 w-3 text-emerald-600" /> : <Copy className="h-3 w-3" />}
          <span>{copiedUnc ? t('copied') : t('copy_network_path')}</span>
        </button>
      </div>
    ) : null
  );
};
