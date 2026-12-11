import React from 'react';
import {
  OSAppLayout,
  OSSidebar,
  OSInspector,
  Loading,
} from '../shared/kit';
import { triggerLibraryScan } from './api';
import { Sparkles, RefreshCw } from 'lucide-react';
import { CastModal } from './CastModal';
import './style.css';
import { useMusicView } from './useMusicView';
import { HomeTab } from './HomeTab';
import { KaraokeTab } from './KaraokeTab';
import { MusicSidebarFooter } from './MusicSidebarFooter';
import { NewPlaylistModal } from './NewPlaylistModal';
import { PlayerBar } from './PlayerBar';
import { PlaylistsTab } from './PlaylistsTab';
import { SettingsTab } from './SettingsTab';
import { TrackInspector } from './TrackInspector';
import { TracksTab } from './TracksTab';
import { UploadTab } from './UploadTab';

export const View: React.FC = () => {
  const s = useMusicView();
  const { t, activeTab, setActiveTab, library, selectedPlaylist, setSelectedPlaylist, loading, currentTrack, isPlaying, castModalOpen, setCastModalOpen, selectedTrack, setSelectedTrack, newPlaylistOpen, uploadStatus, uploadProgress, aiQuery, setAiQuery, aiResponse, setAiResponse, aiLoading, audioRef, loadData, onTimeUpdate, onLoadedMetadata, onEnded, processFilesUpload, uploadFileInput, handleAskAI, sidebarNavItems } = s;
  return (
    <div className="nexus-player-app h-full w-full">
      <audio
        ref={audioRef}
        onTimeUpdate={onTimeUpdate}
        onLoadedMetadata={onLoadedMetadata}
        onEnded={onEnded}
      />

      {uploadFileInput}

      <OSAppLayout
        onFilesDrop={processFilesUpload}
        dropLabel={t('drop_action')}
        dropHint={t('drop_hint')}
        isUploading={Boolean(uploadProgress !== null || uploadStatus)}
        uploadStatus={uploadStatus}
        uploadProgress={uploadProgress}
        sidebar={
          <OSSidebar
            title="Nexus Media Player"
            items={sidebarNavItems}
            activeId={activeTab}
            onSelect={(id) => {
              setActiveTab(id as typeof activeTab);
              if (id !== 'playlists') setSelectedPlaylist(null);
            }}
            footer={library ? <MusicSidebarFooter s={s} /> : null}
          />
        }
        content={
          <div className="flex h-full flex-col overflow-hidden bg-slate-50 text-slate-900">
            <header className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200/80 bg-white/60 px-5 py-3">
              <div className="flex items-center gap-3">
                <span className="text-sm font-bold text-slate-900 capitalize">
                  {selectedPlaylist ? selectedPlaylist.name : t(`tab_${activeTab}`)}
                </span>
                {currentTrack && isPlaying && (
                  <div className="flex items-center gap-1">
                    <span className="nexus-eq-bar" />
                    <span className="nexus-eq-bar" />
                    <span className="nexus-eq-bar" />
                    <span className="nexus-eq-bar" />
                  </div>
                )}
              </div>

              <div className="flex items-center gap-2">
                <form onSubmit={handleAskAI} className="relative flex items-center">
                  <Sparkles className="absolute left-2.5 h-3.5 w-3.5 text-amber-600" />
                  <input
                    type="text"
                    placeholder={t('ask_ai_placeholder')}
                    value={aiQuery}
                    onChange={(e) => setAiQuery(e.target.value)}
                    className="w-56 rounded-full border border-slate-300 bg-white py-1 pl-8 pr-3 text-xs text-slate-900 placeholder-slate-500 focus:border-sky-400 focus:outline-none"
                  />
                  {aiLoading && (
                    <span className="absolute right-2.5 text-[10px] text-amber-600 animate-pulse">…</span>
                  )}
                </form>

                <button
                  type="button"
                  onClick={() => {
                    void loadData();
                    void triggerLibraryScan();
                  }}
                  title={t('refresh_library')}
                  className="rounded-lg border border-slate-300 bg-slate-100 p-1.5 text-slate-600 hover:bg-slate-200 transition"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                </button>
              </div>
            </header>

            {aiResponse && (
              <div className="flex items-center justify-between border-b border-amber-500/30 bg-amber-500/10 px-5 py-2 text-xs text-amber-800">
                <div className="flex items-center gap-2">
                  <Sparkles className="h-4 w-4 text-amber-600 shrink-0" />
                  <span>{aiResponse}</span>
                </div>
                <button
                  type="button"
                  onClick={() => setAiResponse(null)}
                  className="p-1 hover:text-slate-900"
                >
                  ×
                </button>
              </div>
            )}

            <div className="flex-1 overflow-auto p-5">
              {loading && <Loading label={t('loading')} />}

              {!loading && activeTab === 'home' && (
                <HomeTab s={s} />
              )}

              {!loading && (activeTab === 'tracks' || (activeTab === 'playlists' && selectedPlaylist)) && (
                <TracksTab s={s} />
              )}

              {!loading && activeTab === 'playlists' && !selectedPlaylist && (
                <PlaylistsTab s={s} />
              )}

              {!loading && activeTab === 'karaoke' && (
                <KaraokeTab s={s} />
              )}

              {!loading && activeTab === 'upload' && (
                <UploadTab s={s} />
              )}

              {!loading && activeTab === 'settings' && (
                <SettingsTab s={s} />
              )}
            </div>

            <PlayerBar s={s} />

            {newPlaylistOpen && (
              <NewPlaylistModal s={s} />
            )}
          </div>
        }
        inspector={
          <OSInspector
            title={t('details')}
            subtitle={selectedTrack ? selectedTrack.title : t('no_track_selected')}
            onClose={() => setSelectedTrack(null)}
          >
            <TrackInspector s={s} />
          </OSInspector>
        }
        isInspectorOpen={true}
      />

      <CastModal
        isOpen={castModalOpen}
        onClose={() => setCastModalOpen(false)}
        trackId={currentTrack?.id}
        trackTitle={currentTrack?.title}
        trackArtist={currentTrack?.artist}
        t={t}
      />
    </div>
  );
};

export default View;
