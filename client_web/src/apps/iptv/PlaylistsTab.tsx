import React from 'react';
import { Empty } from '../shared/kit';
import { addPlaylist, refreshPlaylist, removePlaylist } from './api';
import { ListVideo, RefreshCw, Trash2 } from 'lucide-react';
import { IptvState } from './useIptvView';

export const PlaylistsTab: React.FC<{ readonly s: IptvState }> = ({ s }) => {
  const { t, newPlaylistName, setNewPlaylistName, newPlaylistUrl, setNewPlaylistUrl, busy, run, data } = s;
  return (
    <div className="flex flex-col gap-6 max-w-4xl">
      <div className="rounded-xl border border-slate-200 bg-white/60 p-4">
        <h3 className="text-sm font-bold text-slate-900 mb-3 flex items-center gap-2">
          <ListVideo className="h-4 w-4 text-purple-600" />
          <span>{t('active_playlists')}</span>
        </h3>

        {!data || data.playlists.length === 0 ? (
          <Empty>{t('playlists_empty')}</Empty>
        ) : (
          <div className="flex flex-col gap-2">
            {data.playlists.map((pl) => (
              <div
                key={pl.id}
                className="flex items-center justify-between gap-3 rounded-lg border border-slate-200 bg-slate-50/70 p-3"
              >
                <div>
                  <h4 className="text-xs font-bold text-slate-900">{pl.name}</h4>
                  <p className="text-[10px] text-slate-500">
                    {pl.source === 'url' ? t('source_remote_url') : t('source_uploaded_file')} ·{' '}
                    {pl.count} canali
                  </p>
                </div>

                <div className="flex items-center gap-1.5">
                  {pl.has_url && (
                    <button
                      type="button"
                      onClick={() => void run(() => refreshPlaylist(pl.id))}
                      className="p-1.5 text-slate-500 hover:text-slate-900 transition"
                      title={t('refresh')}
                    >
                      <RefreshCw className="h-4 w-4" />
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void run(() => removePlaylist(pl.id))}
                    className="p-1.5 text-rose-600 hover:text-rose-700 transition"
                    title={t('delete')}
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="rounded-xl border border-slate-200 bg-white/60 p-4">
        <h3 className="text-sm font-bold text-slate-900 mb-3">{t('add_playlist_url_title')}</h3>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!newPlaylistName.trim() || !newPlaylistUrl.trim()) return;
            await run(() => addPlaylist(newPlaylistName.trim(), newPlaylistUrl.trim(), ''));
            setNewPlaylistName('');
            setNewPlaylistUrl('');
          }}
          className="flex flex-col gap-3"
        >
          <div>
            <label className="block text-[11px] font-bold text-slate-500 mb-1">{t('playlist_name')}</label>
            <input
              type="text"
              required
              value={newPlaylistName}
              onChange={(e) => setNewPlaylistName(e.target.value)}
              placeholder="es. Canali Nazionali & Sport"
              className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
            />
          </div>
          <div>
            <label className="block text-[11px] font-bold text-slate-500 mb-1">{t('playlist_url')}</label>
            <input
              type="url"
              required
              value={newPlaylistUrl}
              onChange={(e) => setNewPlaylistUrl(e.target.value)}
              placeholder="https://provider.example/live/playlist.m3u8"
              className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
            />
          </div>
          <button
            type="submit"
            disabled={busy}
            className="mt-2 rounded-lg bg-cyan-600 px-4 py-2 text-xs font-bold text-white hover:bg-cyan-500 disabled:opacity-50 self-start"
          >
            {t('add_playlist')}
          </button>
        </form>
      </div>
    </div>
  );
};
