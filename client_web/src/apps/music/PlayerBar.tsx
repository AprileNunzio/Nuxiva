import React from 'react';
import { getCoverUrl } from './api';
import {
  Play,
  Pause,
  SkipForward,
  SkipBack,
  Shuffle,
  Repeat,
  Volume2,
  VolumeX,
  Heart,
  Music,
  Mic2,
  Cast,
} from 'lucide-react';
import { formatDuration } from './model';
import { MusicState } from './useMusicView';

export const PlayerBar: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, activeTab, setActiveTab, currentTrack, isPlaying, currentTime, setCurrentTime, duration, volume, setVolume, isMuted, setIsMuted, isShuffle, setIsShuffle, isRepeat, setIsRepeat, setCastModalOpen, audioRef, videoRef, togglePlayPause, handleNext, handlePrev, handleToggleLike } = s;
  return (
    <footer className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-200 bg-white px-4 py-2.5">
      <div className="flex items-center gap-3 min-w-0 w-60">
        <div className="h-11 w-11 shrink-0 overflow-hidden rounded-lg bg-slate-100 flex items-center justify-center">
          {currentTrack?.cover ? (
            <img src={getCoverUrl(currentTrack.album_key)} alt="" className="h-full w-full object-cover" />
          ) : (
            <Music className="h-5 w-5 text-slate-500" />
          )}
        </div>
        <div className="min-w-0 flex-1">
          <span className="block truncate text-xs font-bold text-slate-900">
            {currentTrack ? currentTrack.title : t('no_track_selected')}
          </span>
          <span className="block truncate text-[11px] text-slate-500">
            {currentTrack ? currentTrack.artist : t('select_from_library')}
          </span>
        </div>
        {currentTrack && (
          <button
            type="button"
            onClick={() => void handleToggleLike(currentTrack)}
            className={`p-1 transition ${
              currentTrack.liked ? 'text-rose-500' : 'text-slate-500 hover:text-slate-600'
            }`}
          >
            <Heart className="h-4 w-4 fill-current" />
          </button>
        )}
      </div>

      <div className="flex flex-col items-center gap-1 flex-1 max-w-md">
        <div className="flex items-center gap-4">
          <button
            type="button"
            onClick={() => setIsShuffle((v) => !v)}
            title={t('shuffle')}
            className={`p-1 transition ${isShuffle ? 'text-sky-600' : 'text-slate-500 hover:text-slate-900'}`}
          >
            <Shuffle className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={handlePrev}
            title={t('prev')}
            className="p-1 text-slate-600 hover:text-slate-900 transition"
          >
            <SkipBack className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={togglePlayPause}
            title={isPlaying ? t('pause') : t('play')}
            className="rounded-full bg-white p-2 text-slate-950 hover:scale-105 transition"
          >
            {isPlaying ? <Pause className="h-4 w-4" /> : <Play className="h-4 w-4" />}
          </button>
          <button
            type="button"
            onClick={handleNext}
            title={t('next')}
            className="p-1 text-slate-600 hover:text-slate-900 transition"
          >
            <SkipForward className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={() => setIsRepeat((v) => !v)}
            title={t('repeat')}
            className={`p-1 transition ${isRepeat ? 'text-sky-600' : 'text-slate-500 hover:text-slate-900'}`}
          >
            <Repeat className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="flex items-center gap-2 w-full text-[10px] font-mono text-slate-500">
          <span>{formatDuration(currentTime)}</span>
          <input
            type="range"
            min={0}
            max={duration || 100}
            value={currentTime}
            onChange={(e) => {
              const newTime = Number(e.target.value);
              setCurrentTime(newTime);
              const el = currentTrack?.is_video ? videoRef.current : audioRef.current;
              if (el) el.currentTime = newTime;
            }}
            className="h-1 flex-1 cursor-pointer accent-sky-400 rounded-lg bg-slate-100"
          />
          <span>{formatDuration(duration)}</span>
        </div>
      </div>

      <div className="flex items-center gap-3">
        <button
          type="button"
          onClick={() => setActiveTab('karaoke')}
          title={t('open_karaoke')}
          className={`rounded-lg p-1.5 transition ${
            activeTab === 'karaoke' ? 'bg-amber-500/20 text-amber-600' : 'text-slate-500 hover:text-slate-900'
          }`}
        >
          <Mic2 className="h-4 w-4" />
        </button>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => {
              const nextMute = !isMuted;
              setIsMuted(nextMute);
              const el = currentTrack?.is_video ? videoRef.current : audioRef.current;
              if (el) el.muted = nextMute;
            }}
            className="text-slate-500 hover:text-slate-900"
          >
            {isMuted || volume === 0 ? <VolumeX className="h-4 w-4" /> : <Volume2 className="h-4 w-4" />}
          </button>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={isMuted ? 0 : volume}
            onChange={(e) => {
              const newVol = Number(e.target.value);
              setVolume(newVol);
              setIsMuted(false);
              const el = currentTrack?.is_video ? videoRef.current : audioRef.current;
              if (el) {
                el.volume = newVol;
                el.muted = false;
              }
            }}
            className="h-1 w-18 cursor-pointer accent-sky-400 rounded-lg bg-slate-100"
          />

          <button
            type="button"
            onClick={() => setCastModalOpen(true)}
            className="ml-1 rounded-lg p-1.5 text-slate-500 hover:text-sky-700 hover:bg-slate-100 transition"
            title="Trasmetti Musica (Google Home, Nest Hub, Sonos, Bose, Smart TV)"
          >
            <Cast className="h-4 w-4" />
          </button>
        </div>
      </div>
    </footer>
  );
};
