import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useOSApp, useWindowToolbar } from '../../app_shell/window_manager/WindowContext';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { useOSFileUpload } from '../shared/kit';
import {
  fetchLibraryOverview,
  fetchHome,
  fetchTracks,
  searchMusic,
  fetchPlaylists,
  createPlaylist,
  fetchLyrics,
  toggleLike,
  reportPlayed,
  uploadMediaFile,
  triggerLibraryScan,
  getStreamUrl,
  askMusicMCP,
  fetchMusicSettings,
  saveMusicSettings,
} from './api';
import { Track, Playlist, LyricsResponse, LibraryOverview, HomeMixes, MusicSettings } from './types';
import {
  ListMusic,
  Music,
  Mic2,
  UploadCloud,
  Compass,
  Sliders,
} from 'lucide-react';

export function useMusicView() {
  const { t } = useScopedI18n('apps/music');
  const os = useOSApp();

  const [activeTab, setActiveTab] = useState<'home' | 'tracks' | 'playlists' | 'karaoke' | 'upload' | 'settings'>('home');
  const [library, setLibrary] = useState<LibraryOverview | null>(null);
  const [homeData, setHomeData] = useState<HomeMixes | null>(null);
  const [tracks, setTracks] = useState<readonly Track[]>([]);
  const [playlists, setPlaylists] = useState<readonly Playlist[]>([]);
  const [selectedPlaylist, setSelectedPlaylist] = useState<Playlist | null>(null);
  const [loading, setLoading] = useState(true);

  const [musicSettings, setMusicSettings] = useState<MusicSettings>({
    NUXIVA_MUSIC_SCANNER_ENABLED: '1',
    NUXIVA_MUSIC_SCAN_MIN: '15',
    NUXIVA_MUSIC_RECOGNITION: '1',
    NUXIVA_MUSIC_IDENTIFY: '1',
    NUXIVA_MUSIC_COVERS: '1',
    NUXIVA_MUSIC_LYRICS: '1',
    NUXIVA_MUSIC_ORGANIZE: '1',
    NUXIVA_MUSIC_TRANSCODE: 'auto',
    NUXIVA_MUSIC_TRANSCODE_KBPS: '192',
    NUXIVA_MUSIC_CROSSFADE: '0',
    NUXIVA_MUSIC_RADIO: '1',
    NUXIVA_MUSIC_CAST: '1',
    NUXIVA_MUSIC_VOICE: '1',
    NUXIVA_MUSIC_TAGS: '1',
    NUXIVA_MUSIC_RENAME: '1',
  });
  const [settingsLoading, setSettingsLoading] = useState(false);
  const [settingsSaving, setSettingsSaving] = useState(false);
  const [settingsFeedback, setSettingsFeedback] = useState<string | null>(null);
  const [scanTriggered, setScanTriggered] = useState(false);

  const [currentTrack, setCurrentTrack] = useState<Track | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [volume, setVolume] = useState(0.8);
  const [isMuted, setIsMuted] = useState(false);
  const [isShuffle, setIsShuffle] = useState(false);
  const [isRepeat, setIsRepeat] = useState(false);
  const [castModalOpen, setCastModalOpen] = useState(false);

  const [selectedTrack, setSelectedTrack] = useState<Track | null>(null);
  const [lyricsData, setLyricsData] = useState<LyricsResponse>({});
  const [copiedUnc, setCopiedUnc] = useState(false);

  const [newPlaylistOpen, setNewPlaylistOpen] = useState(false);
  const [playlistName, setPlaylistName] = useState('');
  const [playlistDesc, setPlaylistDesc] = useState('');

  const [uploadStatus, setUploadStatus] = useState<string | null>(null);
  const [uploadProgress, setUploadProgress] = useState<number | null>(null);

  const [aiQuery, setAiQuery] = useState('');
  const [aiResponse, setAiResponse] = useState<string | null>(null);
  const [aiLoading, setAiLoading] = useState(false);

  const audioRef = useRef<HTMLAudioElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const lyricsContainerRef = useRef<HTMLDivElement | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    try {
      const [libData, home, trackList, playlistList] = await Promise.all([
        fetchLibraryOverview().catch(() => null),
        fetchHome().catch(() => null),
        fetchTracks({ limit: 120 }).catch(() => ({ tracks: [], total: 0 })),
        fetchPlaylists().catch(() => []),
      ]);
      if (libData) setLibrary(libData);
      if (home) setHomeData(home);
      setTracks(trackList.tracks || []);
      setPlaylists(playlistList);
    } catch {
    } finally {
      setLoading(false);
    }
  }, []);

  const loadSettings = useCallback(async () => {
    setSettingsLoading(true);
    try {
      const data = await fetchMusicSettings();
      if (data && Object.keys(data).length > 0) {
        setMusicSettings((prev) => ({ ...prev, ...data }));
      }
    } finally {
      setSettingsLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadData();
    void loadSettings();
  }, [loadData, loadSettings]);

  useEffect(() => {
    const tabLabels: Record<string, string> = {
      home: t('tab_home'),
      tracks: t('tab_tracks'),
      playlists: selectedPlaylist ? selectedPlaylist.name : t('tab_playlists'),
      karaoke: t('tab_karaoke'),
      upload: t('tab_upload'),
      settings: t('tab_settings'),
    };

    const crumbs = [
      {
        id: 'root',
        label: 'Nexus Media Player',
        onClick: () => {
          setActiveTab('home');
          setSelectedPlaylist(null);
        },
      },
      {
        id: activeTab,
        label: tabLabels[activeTab] || activeTab,
        onClick: selectedPlaylist
          ? () => setSelectedPlaylist(null)
          : undefined,
      },
    ];

    if (currentTrack) {
      crumbs.push({
        id: `track-${currentTrack.id}`,
        label: currentTrack.title,
        onClick: undefined,
      });
    }

    os.setBreadcrumbs?.(crumbs);
  }, [activeTab, selectedPlaylist, currentTrack, os, t]);

  useEffect(() => {
    os.setStatus({
      connected: true,
      itemCount: tracks.length,
      details: currentTrack
        ? `${isPlaying ? '▶' : '⏸'} ${currentTrack.title} — ${currentTrack.artist}`
        : t('status_available', { count: tracks.length }),
    });
  }, [tracks.length, currentTrack, isPlaying, os, t]);

  useWindowToolbar(
    useCallback(
      (id: string, value?: string) => {
        if (id === 'search') {
          os.setSearchQuery(value || '');
          if (value && activeTab !== 'tracks') {
            setActiveTab('tracks');
          }
        }
        if (id === 'refresh') {
          void loadData();
          void triggerLibraryScan();
        }
      },
      [loadData, activeTab, os]
    )
  );

  const handleSaveSettings = useCallback(async () => {
    setSettingsSaving(true);
    setSettingsFeedback(null);
    try {
      await saveMusicSettings(musicSettings as Record<string, string>);
      setSettingsFeedback(t('settings_saved'));
      setTimeout(() => setSettingsFeedback(null), 4000);
    } catch {
      setSettingsFeedback('Errore durante il salvataggio');
      setTimeout(() => setSettingsFeedback(null), 4000);
    } finally {
      setSettingsSaving(false);
    }
  }, [musicSettings, t]);

  const handleTriggerScan = useCallback(async () => {
    setScanTriggered(true);
    try {
      await triggerLibraryScan();
      await loadData();
      setSettingsFeedback(t('settings_scan_started'));
      setTimeout(() => setSettingsFeedback(null), 4000);
    } catch {
      setSettingsFeedback('Errore avvio scansione');
      setTimeout(() => setSettingsFeedback(null), 4000);
    } finally {
      setTimeout(() => setScanTriggered(false), 2000);
    }
  }, [loadData, t]);

  const handlePlayTrack = useCallback((track: Track) => {
    setCurrentTrack(track);
    setSelectedTrack(track);
    setIsPlaying(true);
    setCurrentTime(0);

    void fetchLyrics(track.id).then(setLyricsData);

    const mediaEl = (track.is_video || track.path?.match(/\.(mp4|webm|mkv)$/i))
      ? videoRef.current
      : audioRef.current;

    if (mediaEl) {
      mediaEl.src = getStreamUrl(track.id);
      mediaEl.currentTime = 0;
      void mediaEl.play();
    }
  }, []);

  const togglePlayPause = () => {
    if (!currentTrack) {
      if (tracks.length > 0) handlePlayTrack(tracks[0]);
      return;
    }
    const mediaEl = currentTrack.is_video ? videoRef.current : audioRef.current;
    if (mediaEl) {
      if (isPlaying) {
        mediaEl.pause();
        setIsPlaying(false);
      } else {
        void mediaEl.play();
        setIsPlaying(true);
      }
    }
  };

  const handleNext = useCallback(() => {
    if (tracks.length === 0) return;
    if (isShuffle) {
      const randIdx = Math.floor(Math.random() * tracks.length);
      handlePlayTrack(tracks[randIdx]);
      return;
    }
    if (!currentTrack) {
      handlePlayTrack(tracks[0]);
      return;
    }
    const curIdx = tracks.findIndex((t) => t.id === currentTrack.id);
    const nextIdx = (curIdx + 1) % tracks.length;
    handlePlayTrack(tracks[nextIdx]);
  }, [tracks, currentTrack, isShuffle, handlePlayTrack]);

  const handlePrev = useCallback(() => {
    if (tracks.length === 0) return;
    if (!currentTrack) {
      handlePlayTrack(tracks[0]);
      return;
    }
    const curIdx = tracks.findIndex((t) => t.id === currentTrack.id);
    const prevIdx = (curIdx - 1 + tracks.length) % tracks.length;
    handlePlayTrack(tracks[prevIdx]);
  }, [tracks, currentTrack, handlePlayTrack]);

  const onTimeUpdate = (e: React.SyntheticEvent<HTMLMediaElement>) => {
    const el = e.currentTarget;
    setCurrentTime(el.currentTime);
  };

  const onLoadedMetadata = (e: React.SyntheticEvent<HTMLMediaElement>) => {
    const el = e.currentTarget;
    setDuration(el.duration);
  };

  const onEnded = () => {
    if (currentTrack) {
      void reportPlayed(currentTrack.id, currentTime, true);
    }
    if (isRepeat) {
      const mediaEl = currentTrack?.is_video ? videoRef.current : audioRef.current;
      if (mediaEl) {
        mediaEl.currentTime = 0;
        void mediaEl.play();
      }
    } else {
      handleNext();
    }
  };

  const handleToggleLike = async (track: Track) => {
    const newLiked = !track.liked;
    try {
      await toggleLike(track.id, newLiked);
      setTracks((prev) =>
        prev.map((t) => (t.id === track.id ? { ...t, liked: newLiked } : t))
      );
      if (currentTrack?.id === track.id) {
        setCurrentTrack((prev) => (prev ? { ...prev, liked: newLiked } : null));
      }
      if (selectedTrack?.id === track.id) {
        setSelectedTrack((prev) => (prev ? { ...prev, liked: newLiked } : null));
      }
    } catch {
    }
  };

  const processFilesUpload = useCallback(async (files: File[]) => {
    if (!files || files.length === 0) return;
    setUploadStatus(t('uploading_files', { count: files.length }));
    setUploadProgress(10);
    try {
      for (let i = 0; i < files.length; i++) {
        await uploadMediaFile(files[i]);
        setUploadProgress(Math.round(((i + 1) / files.length) * 100));
      }
      setUploadStatus(t('upload_success'));
      await triggerLibraryScan().catch(() => {});
      await loadData();
      setTimeout(() => {
        setUploadStatus(null);
        setUploadProgress(null);
      }, 2000);
    } catch (err) {
      setUploadStatus(t('upload_error', { error: err instanceof Error ? err.message : '' }));
    }
  }, [loadData, t]);

  const { openPicker: openUploadPicker, fileInput: uploadFileInput } = useOSFileUpload(
    processFilesUpload,
    {
      accept: 'audio/*,video/*,.mp3,.flac,.wav,.ogg,.m4a,.aac,.opus,.mp4,.webm,.mkv,.mov',
      multiple: true,
    }
  );

  const handleCreatePlaylist = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!playlistName.trim()) return;
    try {
      const res = await createPlaylist(playlistName.trim(), playlistDesc.trim());
      setNewPlaylistOpen(false);
      setPlaylistName('');
      setPlaylistDesc('');
      const updatedPlaylists = await fetchPlaylists();
      setPlaylists(updatedPlaylists);
      const created = updatedPlaylists.find((p) => p.id === res.id);
      if (created) setSelectedPlaylist(created);
    } catch (err) {
      alert(t('playlist_create_error') + (err instanceof Error ? `: ${err.message}` : ''));
    }
  };

  const handleAskAI = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!aiQuery.trim()) return;
    setAiLoading(true);
    setAiResponse(null);
    try {
      const reply = await askMusicMCP(aiQuery.trim());
      setAiResponse(reply);
      const matched = await searchMusic(aiQuery.trim());
      if (matched.tracks && matched.tracks.length > 0) {
        handlePlayTrack(matched.tracks[0]);
      }
    } catch (err) {
      setAiResponse(t('ai_error', { error: err instanceof Error ? err.message : '' }));
    } finally {
      setAiLoading(false);
    }
  };

  const searchQuery = (os.searchQuery || '').trim().toLowerCase();
  const displayedTracks = useMemo(() => {
    let list = selectedPlaylist?.tracks || tracks;
    if (searchQuery) {
      list = list.filter(
        (t) =>
          t.title.toLowerCase().includes(searchQuery) ||
          t.artist.toLowerCase().includes(searchQuery) ||
          t.album.toLowerCase().includes(searchQuery)
      );
    }
    return list;
  }, [selectedPlaylist, tracks, searchQuery]);

  const activeLyricIndex = useMemo(() => {
    if (!lyricsData.synced || lyricsData.synced.length === 0) return -1;
    let idx = -1;
    for (let i = 0; i < lyricsData.synced.length; i++) {
      if (currentTime >= lyricsData.synced[i].time) {
        idx = i;
      } else {
        break;
      }
    }
    return idx;
  }, [lyricsData.synced, currentTime]);

  useEffect(() => {
    if (activeLyricIndex >= 0 && lyricsContainerRef.current) {
      const activeEl = lyricsContainerRef.current.children[activeLyricIndex] as HTMLElement | undefined;
      if (activeEl) {
        activeEl.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }
    }
  }, [activeLyricIndex]);

  const sidebarNavItems = [
    {
      id: 'home',
      label: t('tab_home'),
      icon: <Compass className="h-4 w-4 text-sky-600" />,
    },
    {
      id: 'tracks',
      label: t('tab_tracks'),
      icon: <Music className="h-4 w-4 text-emerald-600" />,
      count: tracks.length,
    },
    {
      id: 'playlists',
      label: t('tab_playlists'),
      icon: <ListMusic className="h-4 w-4 text-purple-600" />,
      count: playlists.length,
    },
    {
      id: 'karaoke',
      label: t('tab_karaoke'),
      icon: <Mic2 className="h-4 w-4 text-amber-600" />,
    },
    {
      id: 'upload',
      label: t('tab_upload'),
      icon: <UploadCloud className="h-4 w-4 text-blue-600" />,
    },
    {
      id: 'settings',
      label: t('tab_settings'),
      icon: <Sliders className="h-4 w-4 text-cyan-600" />,
    },
  ];

  return {
    t, os, activeTab, setActiveTab, library, setLibrary, homeData, setHomeData, tracks, setTracks, playlists,
    setPlaylists, selectedPlaylist, setSelectedPlaylist, loading, setLoading, musicSettings, setMusicSettings,
    settingsLoading, setSettingsLoading, settingsSaving, setSettingsSaving, settingsFeedback,
    setSettingsFeedback, scanTriggered, setScanTriggered, currentTrack, setCurrentTrack, isPlaying,
    setIsPlaying, currentTime, setCurrentTime, duration, setDuration, volume, setVolume, isMuted, setIsMuted,
    isShuffle, setIsShuffle, isRepeat, setIsRepeat, castModalOpen, setCastModalOpen, selectedTrack,
    setSelectedTrack, lyricsData, setLyricsData, copiedUnc, setCopiedUnc, newPlaylistOpen, setNewPlaylistOpen,
    playlistName, setPlaylistName, playlistDesc, setPlaylistDesc, uploadStatus, setUploadStatus,
    uploadProgress, setUploadProgress, aiQuery, setAiQuery, aiResponse, setAiResponse, aiLoading,
    setAiLoading, audioRef, videoRef, lyricsContainerRef, loadData, loadSettings, handleSaveSettings,
    handleTriggerScan, handlePlayTrack, togglePlayPause, handleNext, handlePrev, onTimeUpdate,
    onLoadedMetadata, onEnded, handleToggleLike, processFilesUpload, openUploadPicker, uploadFileInput,
    handleCreatePlaylist, handleAskAI, searchQuery, displayedTracks, activeLyricIndex, sidebarNavItems,
  };
}

export type MusicState = ReturnType<typeof useMusicView>;
