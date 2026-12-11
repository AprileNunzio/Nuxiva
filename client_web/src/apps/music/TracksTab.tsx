import React from 'react';
import { Empty } from '../shared/kit';
import { getCoverUrl } from './api';
import {
  Play,
  Heart,
  Music,
  Film,
} from 'lucide-react';
import { formatDuration } from './model';
import { MusicState } from './useMusicView';

export const TracksTab: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, selectedPlaylist, currentTrack, isPlaying, selectedTrack, setSelectedTrack, handlePlayTrack, handleToggleLike, displayedTracks } = s;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-base font-bold text-slate-900">
            {selectedPlaylist ? selectedPlaylist.name : t('all_tracks')}
          </h2>
          <span className="text-xs text-slate-500">
            {t('tracks_found', { count: displayedTracks.length })}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => {
              if (displayedTracks.length > 0) handlePlayTrack(displayedTracks[0]);
            }}
            className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-3 py-1.5 text-xs font-bold text-slate-950 hover:bg-sky-400 transition"
          >
            <Play className="h-3.5 w-3.5" />
            <span>{t('btn_play_all')}</span>
          </button>
        </div>
      </div>

      {displayedTracks.length === 0 ? (
        <Empty>{t('empty_library')}</Empty>
      ) : (
        <div className="overflow-hidden rounded-xl border border-slate-200 bg-white/50 shadow-sm">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-slate-200 bg-white/80 text-[11px] font-bold uppercase tracking-wider text-slate-500">
                <th className="px-3 py-2 w-10 text-center">{t('th_index')}</th>
                <th className="px-3 py-2">{t('th_title')}</th>
                <th className="px-3 py-2 hidden md:table-cell">{t('th_album')}</th>
                <th className="px-3 py-2 w-20 text-right">{t('th_duration')}</th>
                <th className="px-3 py-2 w-16 text-center">{t('th_actions')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200/60">
              {displayedTracks.map((track, idx) => {
                const isCurrent = currentTrack?.id === track.id;
                const isSelected = selectedTrack?.id === track.id;
                return (
                  <tr
                    key={track.id}
                    onClick={() => setSelectedTrack(track)}
                    onDoubleClick={() => handlePlayTrack(track)}
                    className={`group cursor-pointer transition ${
                      isCurrent
                        ? 'bg-sky-500/10 text-sky-700 font-semibold'
                        : isSelected
                        ? 'bg-slate-100/60'
                        : 'hover:bg-slate-100'
                    }`}
                  >
                    <td className="px-3 py-2 text-center text-slate-500">
                      {isCurrent && isPlaying ? (
                        <div className="flex items-center justify-center gap-0.5">
                          <span className="nexus-eq-bar !h-3" />
                          <span className="nexus-eq-bar !h-4" />
                          <span className="nexus-eq-bar !h-2" />
                        </div>
                      ) : (
                        <span className="group-hover:hidden">{idx + 1}</span>
                      )}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          handlePlayTrack(track);
                        }}
                        className="hidden group-hover:inline-flex text-sky-600"
                      >
                        <Play className="h-3.5 w-3.5" />
                      </button>
                    </td>
                    <td className="px-3 py-2">
                      <div className="flex items-center gap-2.5 truncate">
                        <div className="h-8 w-8 shrink-0 overflow-hidden rounded bg-slate-100 flex items-center justify-center">
                          {track.cover ? (
                            <img src={getCoverUrl(track.album_key)} alt="" className="h-full w-full object-cover" />
                          ) : track.is_video ? (
                            <Film className="h-4 w-4 text-purple-600" />
                          ) : (
                            <Music className="h-4 w-4 text-slate-500" />
                          )}
                        </div>
                        <div className="truncate">
                          <span className="block truncate font-medium text-slate-900">{track.title}</span>
                          <span className="block truncate text-[11px] text-slate-500">{track.artist}</span>
                        </div>
                      </div>
                    </td>
                    <td className="px-3 py-2 text-slate-500 hidden md:table-cell truncate">
                      {track.album || '—'}
                    </td>
                    <td className="px-3 py-2 text-right font-mono text-slate-500">
                      {formatDuration(track.duration)}
                    </td>
                    <td className="px-3 py-2 text-center">
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          void handleToggleLike(track);
                        }}
                        className={`p-1 transition ${
                          track.liked ? 'text-rose-500' : 'text-slate-500 hover:text-slate-600'
                        }`}
                      >
                        <Heart className="h-3.5 w-3.5 fill-current" />
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
};
