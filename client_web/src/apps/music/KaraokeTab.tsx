import React from 'react';
import { getCoverUrl } from './api';
import { Mic2, Disc } from 'lucide-react';
import { MusicState } from './useMusicView';

export const KaraokeTab: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, currentTrack, lyricsData, videoRef, lyricsContainerRef, onTimeUpdate, onLoadedMetadata, onEnded, activeLyricIndex } = s;
  return (
    <div className="flex h-full flex-col lg:flex-row gap-6">
      <div className="flex-1 flex flex-col items-center justify-center rounded-2xl border border-slate-200 bg-white/80 p-6 overflow-hidden">
        {currentTrack?.is_video || currentTrack?.path?.match(/\.(mp4|webm|mkv)$/i) ? (
          <div className="w-full aspect-video rounded-xl overflow-hidden bg-black flex items-center justify-center shadow-2xl">
            <video
              ref={videoRef}
              controls
              onTimeUpdate={onTimeUpdate}
              onLoadedMetadata={onLoadedMetadata}
              onEnded={onEnded}
              className="h-full w-full object-contain"
            />
          </div>
        ) : (
          <div className="flex flex-col items-center justify-center gap-4 text-center my-auto">
            <div className="relative h-44 w-44 rounded-2xl overflow-hidden border border-sky-500/30 bg-slate-100 shadow-2xl flex items-center justify-center">
              {currentTrack?.cover ? (
                <img
                  src={getCoverUrl(currentTrack.album_key)}
                  alt=""
                  className="h-full w-full object-cover"
                />
              ) : (
                <Disc className="h-20 w-20 text-sky-600 animate-spin" style={{ animationDuration: '8s' }} />
              )}
            </div>
            <div>
              <h3 className="text-lg font-black text-slate-900">{currentTrack?.title || t('select_track_prompt')}</h3>
              <p className="text-sm text-slate-500">{currentTrack?.artist || 'Nexus Media Player'}</p>
            </div>
          </div>
        )}
      </div>

      <div className="w-full lg:w-96 flex flex-col rounded-2xl border border-slate-200 bg-white/60 p-4">
        <header className="border-b border-slate-200 pb-3 mb-3">
          <div className="flex items-center gap-2">
            <Mic2 className="h-4 w-4 text-amber-600" />
            <h4 className="text-xs font-bold text-slate-900 uppercase tracking-wider">{t('karaoke_title')}</h4>
          </div>
          <p className="text-[11px] text-slate-500 mt-0.5">{t('karaoke_hint')}</p>
        </header>

        <div
          ref={lyricsContainerRef}
          className="flex-1 overflow-y-auto flex flex-col gap-2 p-2 text-center text-sm"
        >
          {lyricsData.synced && lyricsData.synced.length > 0 ? (
            lyricsData.synced.map((line, idx) => (
              <div
                key={`${line.time}-${idx}`}
                className={`nexus-karaoke-line ${
                  idx === activeLyricIndex ? 'nexus-karaoke-active' : ''
                }`}
              >
                {line.text}
              </div>
            ))
          ) : lyricsData.plain ? (
            <pre className="whitespace-pre-wrap font-sans text-xs text-slate-600 leading-relaxed">
              {lyricsData.plain}
            </pre>
          ) : (
            <div className="my-auto text-xs text-slate-500">
              {currentTrack ? t('lyrics_empty') : t('karaoke_start_prompt')}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
