import React from 'react';
import { formatBytes, formatTime } from '../shared/kit';
import { getFileUrl } from './api';
import { Folder, Copy, Download, Eye, HardDrive } from 'lucide-react';
import { ExplorerState } from './useExplorerView';

export const ExplorerInspector: React.FC<{ readonly s: ExplorerState }> = ({ s }) => {
  const { t, lang, setSubpath, uncPath, selectedItem, setOpenFile, handleCopyUnc, getFileIcon } = s;
  return (
    selectedItem ? (
      <div className="flex flex-col gap-4">
        <div className="flex flex-col items-center justify-center gap-2 rounded-xl border border-slate-200/80 bg-slate-50/70 p-4 text-center">
          <div className="rounded-xl bg-white p-3 shadow-xs">
            {getFileIcon(selectedItem)}
          </div>
          <strong className="text-xs font-bold text-slate-900 break-all">{selectedItem.name}</strong>
          <span className="text-[11px] text-slate-400">
            {selectedItem.is_dir ? t('shared_folder') : `${selectedItem.ext.toUpperCase() || t('file')} · ${formatBytes(selectedItem.size)}`}
          </span>
        </div>

        {!selectedItem.is_dir && ['.png', '.jpg', '.jpeg', '.gif', '.svg', '.webp'].includes(selectedItem.ext.toLowerCase()) && (
          <div className="overflow-hidden rounded-lg border border-slate-200 bg-slate-100 flex items-center justify-center p-1 max-h-40">
            <img
              src={getFileUrl(selectedItem.path)}
              alt={selectedItem.name}
              className="max-h-36 max-w-full rounded object-contain"
            />
          </div>
        )}

        <div className="flex flex-col gap-2 rounded-lg border border-slate-200/70 bg-white p-3 text-xs">
          <div>
            <span className="block text-[10px] font-bold uppercase text-slate-400">{t('internal_path')}</span>
            <span className="font-mono text-slate-700 break-all select-text">{selectedItem.path}</span>
          </div>
          <div>
            <span className="block text-[10px] font-bold uppercase text-slate-400">{t('windows_network_path')}</span>
            <div className="flex items-center justify-between gap-1 mt-0.5">
              <span className="font-mono text-[11px] text-slate-700 break-all select-text">
                {uncPath ? `${uncPath}\\${selectedItem.name}` : selectedItem.name}
              </span>
              <button
                type="button"
                onClick={() => void handleCopyUnc(uncPath ? `${uncPath}\\${selectedItem.name}` : selectedItem.name)}
                className="p-1 text-slate-400 hover:text-slate-700"
                title={t('copy_network_path')}
              >
                <Copy className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
          {!selectedItem.is_dir && (
            <div>
              <span className="block text-[10px] font-bold uppercase text-slate-400">{t('size')}</span>
              <span className="font-mono text-slate-700">{formatBytes(selectedItem.size)}</span>
            </div>
          )}
          {selectedItem.mtime > 0 && (
            <div>
              <span className="block text-[10px] font-bold uppercase text-slate-400">{t('last_modified')}</span>
              <span className="text-slate-700">{formatTime(selectedItem.mtime, lang)}</span>
            </div>
          )}
        </div>

        <div className="flex flex-col gap-2">
          {selectedItem.is_dir ? (
            <button
              type="button"
              onClick={() => setSubpath(selectedItem.path)}
              className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg bg-blue-600 px-3 py-2 text-xs font-semibold text-white hover:bg-blue-700 transition"
            >
              <Folder className="h-4 w-4" />
              <span>{t('open_folder')}</span>
            </button>
          ) : (
            <>
              <button
                type="button"
                onClick={() => setOpenFile(selectedItem)}
                className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg bg-blue-600 px-3 py-2 text-xs font-semibold text-white hover:bg-blue-700 transition"
              >
                <Eye className="h-4 w-4" />
                <span>{t('open_preview')}</span>
              </button>
              <a
                href={getFileUrl(selectedItem.path)}
                download={selectedItem.name}
                className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50 transition"
              >
                <Download className="h-4 w-4" />
                <span>{t('download_file')}</span>
              </a>
            </>
          )}
        </div>
      </div>
    ) : (
      <div className="flex h-full flex-col items-center justify-center gap-3 p-6 text-center text-slate-400">
        <div className="rounded-full bg-slate-100 p-4 text-slate-400">
          <HardDrive className="h-8 w-8" />
        </div>
        <div>
          <strong className="block text-xs font-semibold text-slate-700">{t('no_selection')}</strong>
          <p className="text-[11px] text-slate-400 mt-1">
            {t('no_selection_hint')}
          </p>
        </div>
      </div>
    )
  );
};
