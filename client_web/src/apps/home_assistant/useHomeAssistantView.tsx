import { useCallback, useEffect, useMemo, useState } from 'react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { useOSApp } from '../../app_shell/window_manager/WindowContext';
import { getOverview, getEntities, getRooms, getEnergy, getAutomations, toggleAutomation, runAutomation, controlDevice, askAssist, syncHome, importPlaces } from './api';
import type { Entity, Area, Floor, RoomItem, AutomationItem, EnergyData, HomeOverview } from './types';
import { Tab } from './model';

export function useHomeAssistantView() {
  const { openApp } = useOSApp();
  const { t, lang } = useScopedI18n('apps/home_assistant');

  const [tab, setTab] = useState<Tab>('devices');
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [actionMsg, setActionMsg] = useState('');

  const [overview, setOverview] = useState<HomeOverview | null>(null);
  const [entities, setEntities] = useState<readonly Entity[]>([]);
  const [areas, setAreas] = useState<readonly Area[]>([]);
  const [floors, setFloors] = useState<readonly Floor[]>([]);
  const [rooms, setRooms] = useState<readonly RoomItem[]>([]);
  const [automations, setAutomations] = useState<readonly AutomationItem[]>([]);
  const [energy, setEnergy] = useState<EnergyData | null>(null);

  const [search, setSearch] = useState('');
  const [domainFilter, setDomainFilter] = useState('all');
  const [roomFilter, setRoomFilter] = useState('all');

  const [assistQuery, setAssistQuery] = useState('');
  const [assistResult, setAssistResult] = useState<{ speech: string; source?: string; ok: boolean } | null>(null);
  const [assistBusy, setAssistBusy] = useState(false);

  useEffect(() => {
    if (overview?.status === 'not_configured') setTab('settings');
  }, [overview?.status]);

  const loadData = useCallback(async () => {
    setLoading(true);
    try {
      const [ov, ent, rm, aut, en] = await Promise.all([
        getOverview().catch(() => null),
        getEntities().catch(() => ({ entities: [], areas: [], floors: [], services: {} })),
        getRooms().catch(() => ({ rooms: [] })),
        getAutomations().catch(() => ({ automations: [] })),
        getEnergy().catch(() => null),
      ]);
      setOverview(ov);
      setEntities(ent.entities || []);
      setAreas(ent.areas || []);
      setFloors(ent.floors || []);
      setRooms(rm.rooms || []);
      setAutomations(aut.automations || []);
      setEnergy(en);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadData();
    const timer = setInterval(() => {
      void getOverview().then(setOverview).catch(() => {});
      void getEnergy().then(setEnergy).catch(() => {});
    }, 15000);
    return () => clearInterval(timer);
  }, [loadData]);

  const handleSync = async () => {
    setBusy(true);
    try {
      const updated = await syncHome();
      setOverview(updated);
      await loadData();
      setActionMsg(t('sync_now') + ' ✓');
      setTimeout(() => setActionMsg(''), 4000);
    } catch (err: unknown) {
      setActionMsg(err instanceof Error ? err.message : 'Errore');
    } finally {
      setBusy(false);
    }
  };

  const handleSyncPlaces = async () => {
    setBusy(true);
    try {
      const res = await importPlaces();
      setActionMsg(`${t('places_synced')} (${res.added} aree)`);
      await loadData();
      setTimeout(() => setActionMsg(''), 4000);
    } catch (err: unknown) {
      setActionMsg(err instanceof Error ? err.message : 'Errore');
    } finally {
      setBusy(false);
    }
  };

  const handleToggleAuto = async (auto: AutomationItem) => {
    const nextOn = auto.state !== 'on';
    setBusy(true);
    try {
      await toggleAutomation(auto.entity_id, nextOn);
      setAutomations((prev) =>
        prev.map((a) => (a.entity_id === auto.entity_id ? { ...a, state: nextOn ? 'on' : 'off' } : a))
      );
    } catch (err: unknown) {
      setActionMsg(err instanceof Error ? err.message : 'Errore');
    } finally {
      setBusy(false);
    }
  };

  const handleRunAuto = async (auto: AutomationItem) => {
    setBusy(true);
    try {
      await runAutomation(auto.entity_id);
      setActionMsg(`${auto.alias}: ${t('run_now')} ✓`);
      setTimeout(() => setActionMsg(''), 3000);
    } catch (err: unknown) {
      setActionMsg(err instanceof Error ? err.message : 'Errore');
    } finally {
      setBusy(false);
    }
  };

  const handleControl = async (entityId: string, service: string, data?: Record<string, unknown>) => {
    setBusy(true);
    try {
      const res = await controlDevice(entityId, service, data);
      if (res.ok && res.state) {
        setEntities((prev) =>
          prev.map((e) => (e.entity_id === entityId ? { ...e, state: res.state! } : e))
        );
      }
    } catch (err: unknown) {
      setActionMsg(err instanceof Error ? err.message : 'Errore');
    } finally {
      setBusy(false);
    }
  };

  const handleAskAssist = async (textToRun?: string) => {
    const q = textToRun || assistQuery;
    if (!q.trim()) return;
    setAssistBusy(true);
    setAssistResult(null);
    try {
      const res = await askAssist(q.trim(), lang);
      setAssistResult({
        speech: res.speech || (res.ok ? 'Eseguito da Home Assistant' : 'Nessuna risposta da Assist'),
        source: res.source,
        ok: res.ok,
      });
    } catch (err: unknown) {
      setAssistResult({
        speech: err instanceof Error ? err.message : 'Errore comunicazione Assist',
        ok: false,
      });
    } finally {
      setAssistBusy(false);
    }
  };

  const filteredEntities = useMemo(() => {
    return entities.filter((e) => {
      if (domainFilter !== 'all' && e.domain !== domainFilter) return false;
      if (roomFilter !== 'all' && e.area_id !== roomFilter) return false;
      if (search.trim()) {
        const s = search.toLowerCase();
        const matchName = e.name.toLowerCase().includes(s);
        const matchId = e.entity_id.toLowerCase().includes(s);
        if (!matchName && !matchId) return false;
      }
      return true;
    });
  }, [entities, domainFilter, roomFilter, search]);

  const sceneEntities = useMemo(() => {
    return entities.filter((e) => e.domain === 'scene');
  }, [entities]);

  const areaNameMap = useMemo(() => {
    const m = new Map<string, string>();
    for (const a of areas) m.set(a.area_id, a.name);
    return m;
  }, [areas]);

  const isOnline = overview?.status === 'online';

  return {
    openApp,
    t,
    lang,
    tab,
    setTab,
    loading,
    setLoading,
    busy,
    setBusy,
    actionMsg,
    setActionMsg,
    overview,
    setOverview,
    entities,
    setEntities,
    areas,
    setAreas,
    floors,
    setFloors,
    rooms,
    setRooms,
    automations,
    setAutomations,
    energy,
    setEnergy,
    search,
    setSearch,
    domainFilter,
    setDomainFilter,
    roomFilter,
    setRoomFilter,
    assistQuery,
    setAssistQuery,
    assistResult,
    setAssistResult,
    assistBusy,
    setAssistBusy,
    loadData,
    handleSync,
    handleSyncPlaces,
    handleToggleAuto,
    handleRunAuto,
    handleControl,
    handleAskAssist,
    filteredEntities,
    sceneEntities,
    areaNameMap,
    isOnline,
  };
}

export type HomeAssistantState = ReturnType<typeof useHomeAssistantView>;
