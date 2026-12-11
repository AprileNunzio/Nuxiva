import React from 'react';
import { Empty } from '../shared/kit';
import { fetchPlaylistDetails, getCoverUrl } from './api';
import {
  Play,
  Pause,
  ListMusic,
  Music,
  Film,
  Mic2,
  Sparkles,
  Plus,
  Clock,
} from 'lucide-react';
import { MusicState } from './useMusicView';

export const HomeTab: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, setActiveTab, homeData, tracks, playlists, setSelectedPlaylist, currentTrack, isPlaying, setNewPlaylistOpen, handlePlayTrack, togglePlayPause } = s;
  return (
    <div className="flex flex-col gap-6">
      <div className="relative overflow-hidden rounded-2xl border border-white/20 bg-gradient-to-r from-sky-600 via-indigo-600 to-purple-700 p-6 shadow-xl shadow-indigo-900/15">
        <div className="pointer-events-none absolute -right-16 -top-16 h-64 w-64 rounded-full bg-white/10 blur-3xl" />
        <div className="pointer-events-none absolute -left-16 -bottom-16 h-64 w-64 rounded-full bg-sky-400/20 blur-3xl" />

        <div className="relative z-10 flex flex-col sm:flex-row items-center gap-6">
          <div className="h-28 w-28 shrink-0 overflow-hidden rounded-2xl border-2 border-white/30 bg-white/15 shadow-2xl backdrop-blur-md flex items-center justify-center">
            {currentTrack?.cover ? (
              <img
                src={getCoverUrl(currentTrack.album_key)}
                alt=""
                className="h-full w-full object-cover"
              />
            ) : (
              <Music className="h-12 w-12 text-slate-900 drop-shadow-md" />
            )}
          </div>
          <div className="flex-1 text-center sm:text-left">
            <span className="inline-flex items-center gap-1.5 rounded-full bg-white/20 px-3 py-0.5 text-[11px] font-bold tracking-wider text-slate-900 uppercase backdrop-blur-md border border-white/25">
              <Sparkles className="h-3 w-3 text-amber-700" />
              <span>{currentTrack ? t('hero_now_playing') : 'Nexus Media Player'}</span>
            </span>
            <h2 className="text-2xl font-black text-slate-900 tracking-tight drop-shadow-sm mt-2">
              {currentTrack ? currentTrack.title : t('hero_explore_title')}
            </h2>
            <p className="text-sm font-medium text-sky-100 mt-1 leading-relaxed">
              {currentTrack
                ? `${currentTrack.artist} · ${currentTrack.album}`
                : t('hero_explore_subtitle', { count: tracks.length })}
            </p>
            <div className="flex flex-wrap items-center justify-center sm:justify-start gap-3 mt-4">
              <button
                type="button"
                onClick={() => {
                  if (currentTrack) togglePlayPause();
                  else if (tracks.length > 0) handlePlayTrack(tracks[0]);
                }}
                className="inline-flex items-center gap-2 rounded-full bg-white px-5 py-2.5 text-xs font-bold text-slate-900 hover:bg-sky-50 shadow-lg shadow-black/10 hover:scale-105 transition transform"
              >
                {isPlaying ? <Pause className="h-4 w-4 text-sky-600" /> : <Play className="h-4 w-4 text-sky-600" />}
                <span>{isPlaying ? t('btn_pause') : t('btn_play_now')}</span>
              </button>
              <button
                type="button"
                onClick={() => setActiveTab('karaoke')}
                className="inline-flex items-center gap-2 rounded-full border border-white/30 bg-white/15 px-4 py-2.5 text-xs font-semibold text-slate-900 hover:bg-white/25 backdrop-blur-md shadow-md transition transform hover:scale-105"
              >
                <Mic2 className="h-3.5 w-3.5 text-amber-700" />
                <span>{t('btn_karaoke_mode')}</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      {homeData?.recent && homeData.recent.length > 0 && (
        <section>
          <h3 className="text-sm font-bold text-slate-900 mb-3 flex items-center gap-2">
            <Clock className="h-4 w-4 text-sky-600" />
            <span>{t('recent_tracks')}</span>
          </h3>
          <div className="grid grid-cols-2 cq-sm:grid-cols-3 cq-md:grid-cols-4 cq-lg:grid-cols-6 gap-3">
            {homeData.recent.slice(0, 6).map((track) => (
              <div
                key={track.id}
                onClick={() => handlePlayTrack(track)}
                className="group flex flex-col gap-2 rounded-xl border border-slate-200 bg-white/60 p-3 hover:border-sky-500/50 hover:bg-slate-100 cursor-pointer transition"
              >
                <div className="relative aspect-square w-full rounded-lg overflow-hidden bg-slate-100 flex items-center justify-center">
                  {track.cover ? (
                    <img src={getCoverUrl(track.album_key)} alt="" className="h-full w-full object-cover" />
                  ) : (
                    <Music className="h-8 w-8 text-slate-500" />
                  )}
                  <button
                    type="button"
                    className="absolute bottom-2 right-2 rounded-full bg-sky-500 p-2 text-slate-950 opacity-0 group-hover:opacity-100 shadow-lg transition transform translate-y-1 group-hover:translate-y-0"
                  >
                    <Play className="h-4 w-4" />
                  </button>
                </div>
                <span className="truncate text-xs font-bold text-slate-900" title={track.title}>
                  {track.title}
                </span>
                <span className="truncate text-[11px] text-slate-500" title={track.artist}>
                  {track.artist}
                </span>
              </div>
            ))}
          </div>
        </section>
      )}

      {tracks.length > 0 && (
        <section>
          <div className="flex items-center justify-between mb-3">
            <h3 className="text-sm font-bold text-slate-900 flex items-center gap-2">
              <Music className="h-4 w-4 text-emerald-600" />
              <span>{t('latest_additions')}</span>
            </h3>
            <button
              type="button"
              onClick={() => setActiveTab('tracks')}
              className="text-xs text-sky-600 hover:text-sky-700 font-medium"
            >
              {t('all_tracks')} ({tracks.length}) →
            </button>
          </div>
          <div className="grid grid-cols-2 cq-sm:grid-cols-3 cq-md:grid-cols-4 cq-lg:grid-cols-6 gap-3">
            {tracks.slice(0, 6).map((track) => (
              <div
                key={track.id}
                onClick={() => handlePlayTrack(track)}
                className="group flex flex-col gap-2 rounded-xl border border-slate-200 bg-white/60 p-3 hover:border-emerald-500/50 hover:bg-slate-100 cursor-pointer transition shadow-sm"
              >
                <div className="relative aspect-square w-full rounded-lg overflow-hidden bg-slate-100 flex items-center justify-center">
                  {track.cover ? (
                    <img src={getCoverUrl(track.album_key)} alt="" className="h-full w-full object-cover" />
                  ) : track.is_video ? (
                    <Film className="h-8 w-8 text-purple-600" />
                  ) : (
                    <Music className="h-8 w-8 text-slate-500" />
                  )}
                  <button
                    type="button"
                    className="absolute bottom-2 right-2 rounded-full bg-emerald-500 p-2 text-slate-950 opacity-0 group-hover:opacity-100 shadow-lg transition transform translate-y-1 group-hover:translate-y-0"
                  >
                    <Play className="h-4 w-4 fill-slate-950" />
                  </button>
                </div>
                <span className="truncate text-xs font-bold text-slate-900" title={track.title}>
                  {track.title}
                </span>
                <span className="truncate text-[11px] text-slate-500" title={track.artist}>
                  {track.artist}
                </span>
              </div>
            ))}
          </div>
        </section>
      )}

      <section>
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-sm font-bold text-slate-900 flex items-center gap-2">
            <ListMusic className="h-4 w-4 text-purple-600" />
            <span>{t('tab_playlists')}</span>
          </h3>
          <button
            type="button"
            onClick={() => setNewPlaylistOpen(true)}
            className="inline-flex items-center gap-1 text-xs text-sky-600 hover:text-sky-700"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{t('new_playlist')}</span>
          </button>
        </div>
        {playlists.length === 0 ? (
          <Empty>{t('empty_playlists')}</Empty>
        ) : (
          <div className="grid grid-cols-2 cq-sm:grid-cols-3 cq-md:grid-cols-4 cq-lg:grid-cols-5 gap-3">
            {playlists.map((pl) => (
              <div
                key={pl.id}
                onClick={() => {
                  setSelectedPlaylist(pl);
                  setActiveTab('playlists');
                  void fetchPlaylistDetails(pl.id).then(setSelectedPlaylist);
                }}
                className="group flex flex-col gap-2 rounded-xl border border-slate-200 bg-white/60 p-3 hover:border-purple-500/50 cursor-pointer transition"
              >
                <div className="aspect-square w-full rounded-lg bg-gradient-to-br from-purple-900/50 to-slate-100 flex items-center justify-center">
                  <ListMusic className="h-10 w-10 text-purple-600 group-hover:scale-110 transition" />
                </div>
                <span className="truncate text-xs font-bold text-slate-900">{pl.name}</span>
                <span className="text-[11px] text-slate-500">{t('tracks_count', { count: pl.count })}</span>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
};
