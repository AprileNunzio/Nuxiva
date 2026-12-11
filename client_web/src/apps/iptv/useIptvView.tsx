import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { useOSApp } from '../../app_shell/window_manager/WindowContext';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { useOSFileUpload } from '../shared/kit';
import {
  TvOverview,
  TvChannel,
  TvChannelPage,
  TvTarget,
  TvTuner,
  TvEpgData,
  TvSettings,
} from './types';
import {
  uploadPlaylistFile,
  setFavorite,
  fetchTuners,
  discoverTuners,
  addTuner,
  removeTuner,
  scanTuner,
  fetchEpg,
  refreshEpg,
  fetchSettings,
  updateSettings,
  play,
  stop,
} from './api';
import { useHlsPlayer } from './useHlsPlayer';
import {
  MonitorPlay,
  Calendar,
  Radio,
  ListVideo,
  Sliders,
} from 'lucide-react';
import { useAction, useResource } from '../shared/useResource';
import { asList } from '../shared/http';

export function useIptvView() {
  const { t } = useScopedI18n('apps/iptv');
  const os = useOSApp();

  const [activeTab, setActiveTab] = useState<'live' | 'epg' | 'tuners' | 'playlists' | 'settings'>('live');
  const [query, setQuery] = useState('');
  const [selectedGroup, setSelectedGroup] = useState('');
  const [onlyFavorites, setOnlyFavorites] = useState(false);
  const [selectedTarget, setSelectedTarget] = useState('display');

  const [selectedChannel, setSelectedChannel] = useState<TvChannel | null>(null);
  const [channelEpg, setChannelEpg] = useState<TvEpgData | null>(null);
  const [epgLoading, setEpgLoading] = useState(false);

  const [activeStreamChannel, setActiveStreamChannel] = useState<TvChannel | null>(null);
  const [streamError, setStreamError] = useState<string | null>(null);
  const [aspectRatio, setAspectRatio] = useState<'16/9' | '4/3' | 'cover'>('16/9');
  const [isMuted, setIsMuted] = useState(false);
  const [volume, setVolume] = useState(0.85);

  const [tunersList, setTunersList] = useState<readonly TvTuner[]>([]);
  const [scanningTunerId, setScanningTunerId] = useState<string | null>(null);
  const [discoveringTuners, setDiscoveringTuners] = useState(false);
  const [showAddTunerModal, setShowAddTunerModal] = useState(false);
  const [newTunerName, setNewTunerName] = useState('');
  const [newTunerType, setNewTunerType] = useState('dvb_t2');
  const [newTunerDevice, setNewTunerDevice] = useState('');

  const [tvSettings, setTvSettings] = useState<TvSettings>({
    vpn_required: false,
    vpn_profile: '',
    epg_url: '',
    epg_auto_refresh: true,
    buffer_size: 'medium',
  });
  const [epgRefreshing, setEpgRefreshing] = useState(false);
  const [epgStatusMessage, setEpgStatusMessage] = useState<string | null>(null);

  const {
    videoRef,
    streamError: hlsError,
    isLoading: streamLoading,
    isPlaying: streamPlaying,
  } = useHlsPlayer(activeStreamChannel?.id ?? null, tvSettings.vpn_required);

  const [newPlaylistName, setNewPlaylistName] = useState('');
  const [newPlaylistUrl, setNewPlaylistUrl] = useState('');
  const [isCastOpen, setIsCastOpen] = useState(false);

  const [uploadStatus, setUploadStatus] = useState<string | null>(null);
  const [uploadProgress, setUploadProgress] = useState<number | null>(null);

  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(60);

  useEffect(() => {
    setPage(1);
  }, [query, selectedGroup, onlyFavorites, pageSize]);

  const overview = useResource<TvOverview>('/api/tv');
  const params = new URLSearchParams({
    q: query.trim().slice(0, 80),
    group: selectedGroup,
    fav: String(onlyFavorites),
    page: String(page),
    limit: String(pageSize),
  });
  const channels = useResource<TvChannelPage>(`/api/tv/channels?${params.toString()}`);
  const targets = useResource<{ targets: TvTarget[] }>('/api/tv/targets');

  const totalChannels = channels.data?.total ?? 0;
  const totalPages = channels.data?.pages ?? (pageSize > 0 ? Math.max(1, Math.ceil(totalChannels / pageSize)) : 1);
  const currentPage = channels.data?.page ?? page;

  const { busy, run } = useAction(() => {
    overview.reload();
    channels.reload();
  });

  const reloadTuners = useCallback(async () => {
    try {
      const res = await fetchTuners();
      if (res && res.tuners) {
        setTunersList(res.tuners);
      }
    } catch {
    }
  }, []);

  const reloadSettings = useCallback(async () => {
    try {
      const res = await fetchSettings();
      if (res) {
        setTvSettings(res);
      }
    } catch {
    }
  }, []);

  useEffect(() => {
    void reloadTuners();
    void reloadSettings();
  }, [reloadTuners, reloadSettings]);

  useEffect(() => {
    if (!selectedChannel) {
      setChannelEpg(null);
      return;
    }
    let cancelled = false;
    setEpgLoading(true);
    fetchEpg(selectedChannel.id)
      .then((data) => {
        if (!cancelled) {
          setChannelEpg(data);
          setEpgLoading(false);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setChannelEpg(null);
          setEpgLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [selectedChannel]);

  const handleFilesUpload = async (files: File[]) => {
    const valid = files.filter((f) =>
      f.name.toLowerCase().endsWith('.m3u') || f.name.toLowerCase().endsWith('.m3u8')
    );
    if (!valid.length) return;
    setUploadStatus(t('uploading_playlist'));
    setUploadProgress(20);
    try {
      for (let i = 0; i < valid.length; i++) {
        await uploadPlaylistFile(valid[i]);
        setUploadProgress(Math.round(((i + 1) / valid.length) * 100));
      }
      setUploadStatus(t('upload_success'));
      overview.reload();
      channels.reload();
      setTimeout(() => {
        setUploadStatus(null);
        setUploadProgress(null);
      }, 3000);
    } catch (err: any) {
      setUploadStatus(err?.message || t('upload_failed'));
      setTimeout(() => setUploadStatus(null), 5000);
    }
  };

  const { openPicker, fileInput } = useOSFileUpload(
    (files) => {
      void handleFilesUpload(files);
    },
    { accept: '.m3u,.m3u8' }
  );

  const handleDiscoverTuners = async () => {
    setDiscoveringTuners(true);
    try {
      const res = await discoverTuners();
      if (res && res.tuners) {
        setTunersList(res.tuners);
      }
      overview.reload();
    } catch {
    } finally {
      setDiscoveringTuners(false);
    }
  };

  const handleAddTunerSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTunerName.trim() || !newTunerDevice.trim()) return;
    try {
      await addTuner({
        name: newTunerName.trim(),
        type: newTunerType,
        device: newTunerDevice.trim(),
      });
      setNewTunerName('');
      setNewTunerDevice('');
      setShowAddTunerModal(false);
      await reloadTuners();
      overview.reload();
    } catch {
    }
  };

  const handleRemoveTuner = async (tid: string) => {
    try {
      await removeTuner(tid);
      await reloadTuners();
      overview.reload();
    } catch {
    }
  };

  const handleScanTuner = async (tid: string) => {
    setScanningTunerId(tid);
    try {
      await scanTuner(tid);
      await reloadTuners();
      overview.reload();
      channels.reload();
    } catch {
    } finally {
      setScanningTunerId(null);
    }
  };

  const handleToggleVpnRequired = async (enabled: boolean) => {
    const updated = { ...tvSettings, vpn_required: enabled };
    setTvSettings(updated);
    try {
      await updateSettings({ vpn_required: enabled });
    } catch {
      void reloadSettings();
    }
  };

  const handleUpdateVpnProfile = async (profile: string) => {
    const updated = { ...tvSettings, vpn_profile: profile };
    setTvSettings(updated);
    try {
      await updateSettings({ vpn_profile: profile });
    } catch {
      void reloadSettings();
    }
  };

  const handleRefreshEpgNow = async () => {
    setEpgRefreshing(true);
    setEpgStatusMessage(t('epg_refreshing'));
    try {
      const res = await refreshEpg(tvSettings.epg_url);
      setEpgStatusMessage(`${res.total_programs} programmi caricati per ${res.channels_with_epg} canali.`);
      if (selectedChannel) {
        const d = await fetchEpg(selectedChannel.id);
        setChannelEpg(d);
      }
    } catch (err: any) {
      setEpgStatusMessage(err?.message || 'Errore aggiornamento EPG');
    } finally {
      setEpgRefreshing(false);
      setTimeout(() => setEpgStatusMessage(null), 6000);
    }
  };

  const handleToggleFavorite = async (ch: TvChannel) => {
    await run(() => setFavorite(ch.id, !ch.favorite));
    channels.reload();
    overview.reload();
  };

  const handlePlayInApp = (channel: TvChannel) => {
    setStreamError(null);
    setActiveStreamChannel(channel);
    setSelectedChannel(channel);
  };

  const handleCastPlay = async (channel: TvChannel, targetDevice: string) => {
    try {
      await run(() => play(channel.id, targetDevice));
    } catch (err: any) {
      if (err?.message?.includes('VPN_REQUIRED')) {
        alert(t('vpn_block_alert'));
      }
    }
  };

  const handleStopAll = async () => {
    setActiveStreamChannel(null);
    setStreamError(null);
    await run(stop);
  };

  const data = overview.data;
  const channelRows = channels.data?.channels ?? [];
  const targetList = asList<TvTarget>(targets.data?.targets);

  const groupsList = useMemo(() => {
    return data?.groups ?? [];
  }, [data?.groups]);

  const sidebarNavItems = [
    {
      id: 'live',
      label: t('tab_live'),
      icon: <MonitorPlay className="h-4 w-4" />,
      count: activeStreamChannel ? 1 : undefined,
    },
    {
      id: 'epg',
      label: t('tab_epg'),
      icon: <Calendar className="h-4 w-4" />,
    },
    {
      id: 'tuners',
      label: t('tab_tuners'),
      icon: <Radio className="h-4 w-4" />,
      count: tunersList.length,
    },
    {
      id: 'playlists',
      label: t('tab_playlists'),
      icon: <ListVideo className="h-4 w-4" />,
      count: data?.playlists?.length,
    },
    {
      id: 'settings',
      label: t('tab_settings'),
      icon: <Sliders className="h-4 w-4" />,
    },
  ];

  return {
    t,
    os,
    activeTab,
    setActiveTab,
    query,
    setQuery,
    selectedGroup,
    setSelectedGroup,
    onlyFavorites,
    setOnlyFavorites,
    selectedTarget,
    setSelectedTarget,
    selectedChannel,
    setSelectedChannel,
    channelEpg,
    setChannelEpg,
    epgLoading,
    setEpgLoading,
    activeStreamChannel,
    setActiveStreamChannel,
    streamError,
    setStreamError,
    aspectRatio,
    setAspectRatio,
    isMuted,
    setIsMuted,
    volume,
    setVolume,
    tunersList,
    setTunersList,
    scanningTunerId,
    setScanningTunerId,
    discoveringTuners,
    setDiscoveringTuners,
    showAddTunerModal,
    setShowAddTunerModal,
    newTunerName,
    setNewTunerName,
    newTunerType,
    setNewTunerType,
    newTunerDevice,
    setNewTunerDevice,
    tvSettings,
    setTvSettings,
    epgRefreshing,
    setEpgRefreshing,
    epgStatusMessage,
    setEpgStatusMessage,
    videoRef,
    hlsError,
    streamLoading,
    streamPlaying,
    newPlaylistName,
    setNewPlaylistName,
    newPlaylistUrl,
    setNewPlaylistUrl,
    isCastOpen,
    setIsCastOpen,
    uploadStatus,
    setUploadStatus,
    uploadProgress,
    setUploadProgress,
    page,
    setPage,
    pageSize,
    setPageSize,
    overview,
    params,
    channels,
    targets,
    totalChannels,
    totalPages,
    currentPage,
    busy,
    run,
    reloadTuners,
    reloadSettings,
    handleFilesUpload,
    openPicker,
    fileInput,
    handleDiscoverTuners,
    handleAddTunerSubmit,
    handleRemoveTuner,
    handleScanTuner,
    handleToggleVpnRequired,
    handleUpdateVpnProfile,
    handleRefreshEpgNow,
    handleToggleFavorite,
    handlePlayInApp,
    handleCastPlay,
    handleStopAll,
    data,
    channelRows,
    targetList,
    groupsList,
    sidebarNavItems,
  };
}

export type IptvState = ReturnType<typeof useIptvView>;
