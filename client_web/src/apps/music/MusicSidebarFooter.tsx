import React from 'react';
import { Disc } from 'lucide-react';
import { MusicState } from './useMusicView';

export const MusicSidebarFooter: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, library } = s;
  return (
    library ? (
      <div className="flex flex-col gap-1.5 rounded-lg border border-slate-300/60 bg-white/80 p-2.5 text-[11px] text-slate-600">
        <div className="flex items-center justify-between font-semibold">
          <span className="flex items-center gap-1.5 text-sky-600">
            <Disc className="h-3.5 w-3.5" />
            <span>{t('library_smb')}</span>
          </span>
          <span className="font-mono text-slate-500">{t('tracks_count', { count: library.tracks })}</span>
        </div>
        <div className="text-[10px] text-slate-500 font-mono truncate" title={library.root}>
          {library.root}
        </div>
      </div>
    ) : null
  );
};
