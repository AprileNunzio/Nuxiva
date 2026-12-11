import React from 'react';
import { fetchPlaylistDetails } from './api';
import { ListMusic, Plus } from 'lucide-react';
import { MusicState } from './useMusicView';

export const PlaylistsTab: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, playlists, setSelectedPlaylist, setNewPlaylistOpen } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between">
        <h2 className="text-base font-bold text-slate-900">{t('tab_playlists')}</h2>
        <button
          type="button"
          onClick={() => setNewPlaylistOpen(true)}
          className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-3 py-1.5 text-xs font-bold text-slate-950 hover:bg-sky-400 transition"
        >
          <Plus className="h-3.5 w-3.5" />
          <span>{t('new_playlist')}</span>
        </button>
      </div>

      <div className="grid grid-cols-2 cq-sm:grid-cols-3 cq-md:grid-cols-4 cq-lg:grid-cols-5 gap-4">
        {playlists.map((pl) => (
          <div
            key={pl.id}
            onClick={() => {
              setSelectedPlaylist(pl);
              void fetchPlaylistDetails(pl.id).then(setSelectedPlaylist);
            }}
            className="group flex flex-col gap-2 rounded-xl border border-slate-200 bg-white/60 p-4 hover:border-purple-500 cursor-pointer transition"
          >
            <div className="aspect-square w-full rounded-lg bg-gradient-to-br from-purple-900/50 to-slate-100 flex items-center justify-center">
              <ListMusic className="h-12 w-12 text-purple-600 group-hover:scale-110 transition" />
            </div>
            <span className="truncate text-sm font-bold text-slate-900">{pl.name}</span>
            <span className="text-xs text-slate-500">{t('tracks_count', { count: pl.count })}</span>
          </div>
        ))}
      </div>
    </div>
  );
};
