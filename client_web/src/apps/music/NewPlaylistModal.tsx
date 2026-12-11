import React from 'react';
import { MusicState } from './useMusicView';

export const NewPlaylistModal: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, setNewPlaylistOpen, playlistName, setPlaylistName, playlistDesc, setPlaylistDesc, handleCreatePlaylist } = s;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-2xs">
      <form
        onSubmit={handleCreatePlaylist}
        className="flex flex-col gap-4 rounded-2xl border border-slate-300 bg-white p-6 max-w-sm w-full shadow-2xl"
      >
        <h3 className="text-sm font-bold text-slate-900">{t('new_playlist')}</h3>
        <input
          type="text"
          autoFocus
          placeholder={t('playlist_name')}
          value={playlistName}
          onChange={(e) => setPlaylistName(e.target.value)}
          className="rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-xs text-slate-900 placeholder-slate-500 focus:border-sky-400 focus:outline-none"
        />
        <input
          type="text"
          placeholder={t('playlist_desc')}
          value={playlistDesc}
          onChange={(e) => setPlaylistDesc(e.target.value)}
          className="rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-xs text-slate-900 placeholder-slate-500 focus:border-sky-400 focus:outline-none"
        />
        <div className="flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={() => setNewPlaylistOpen(false)}
            className="rounded-lg border border-slate-300 px-3 py-1.5 text-xs text-slate-500 hover:text-slate-900"
          >
            {t('cancel')}
          </button>
          <button
            type="submit"
            disabled={!playlistName.trim()}
            className="rounded-lg bg-sky-500 px-4 py-1.5 text-xs font-bold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
          >
            {t('create')}
          </button>
        </div>
      </form>
    </div>
  );
};
