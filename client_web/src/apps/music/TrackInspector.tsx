import React from 'react';
import { getCoverUrl } from './api';
import {
  Play,
  Music,
  Mic2,
  Check,
  Copy,
  Disc,
} from 'lucide-react';
import { formatDuration } from './model';
import { MusicState } from './useMusicView';

export const TrackInspector: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, setActiveTab, selectedTrack, copiedUnc, setCopiedUnc, handlePlayTrack } = s;
  return (
    selectedTrack ? (
      <div className="flex flex-col gap-4 text-xs">
        <div className="aspect-square w-full rounded-xl overflow-hidden bg-slate-100 flex items-center justify-center border border-slate-300 shadow-sm">
          {selectedTrack.cover ? (
            <img src={getCoverUrl(selectedTrack.album_key)} alt="" className="h-full w-full object-cover" />
          ) : (
            <Music className="h-16 w-16 text-slate-500" />
          )}
        </div>

        <div>
          <h4 className="font-bold text-slate-900 text-sm">{selectedTrack.title}</h4>
          <p className="text-slate-500">{selectedTrack.artist}</p>
        </div>

        <div className="flex flex-col gap-2 rounded-lg border border-slate-200/80 bg-slate-50 p-3">
          <div>
            <span className="block text-[10px] font-bold uppercase text-slate-500">{t('th_album')}</span>
            <span className="text-slate-700 font-medium">{selectedTrack.album || '—'}</span>
          </div>
          <div>
            <span className="block text-[10px] font-bold uppercase text-slate-500">{t('genre_and_year')}</span>
            <span className="text-slate-700">{selectedTrack.genre || t('generic_genre')} · {selectedTrack.year || '—'}</span>
          </div>
          <div>
            <span className="block text-[10px] font-bold uppercase text-slate-500">{t('duration_and_bitrate')}</span>
            <span className="font-mono text-slate-700">{formatDuration(selectedTrack.duration)} · {selectedTrack.bitrate ? `${selectedTrack.bitrate} kbps` : 'Audio'}</span>
          </div>
          {selectedTrack.path && (
            <div>
              <span className="block text-[10px] font-bold uppercase text-slate-500">{t('smb_path')}</span>
              <div className="flex items-center justify-between gap-1 mt-0.5">
                <span className="font-mono text-[10px] text-slate-600 truncate">{selectedTrack.path}</span>
                <button
                  type="button"
                  onClick={async () => {
                    await navigator.clipboard.writeText(selectedTrack.path || '');
                    setCopiedUnc(true);
                    setTimeout(() => setCopiedUnc(false), 2000);
                  }}
                  className="p-1 text-slate-500 hover:text-slate-700"
                  title={t('copy_path')}
                >
                  {copiedUnc ? <Check className="h-3 w-3 text-emerald-600" /> : <Copy className="h-3 w-3" />}
                </button>
              </div>
            </div>
          )}
        </div>

        <div className="flex flex-col gap-2">
          <button
            type="button"
            onClick={() => handlePlayTrack(selectedTrack)}
            className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg bg-sky-500 px-3 py-2 text-xs font-bold text-slate-950 hover:bg-sky-400 transition"
          >
            <Play className="h-3.5 w-3.5" />
            <span>{t('play_immediately')}</span>
          </button>

          <button
            type="button"
            onClick={() => {
              handlePlayTrack(selectedTrack);
              setActiveTab('karaoke');
            }}
            className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-2 text-xs font-semibold text-slate-700 hover:bg-slate-50 transition"
          >
            <Mic2 className="h-3.5 w-3.5 text-amber-500" />
            <span>{t('open_karaoke_sing_along')}</span>
          </button>
        </div>
      </div>
    ) : (
      <div className="flex h-full flex-col items-center justify-center gap-2 p-6 text-center text-slate-500">
        <Disc className="h-10 w-10 text-slate-600" />
        <p className="text-xs">{t('inspector_empty_desc')}</p>
      </div>
    )
  );
};
