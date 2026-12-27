import { useCallback, useEffect, useRef, useState } from 'react';
import { dispatchPilotAction, fetchPilotStatus, issuePairingTicket, triggerKillSwitch } from './pilotApi';
import { PilotStatusSnapshot } from './types';

const INITIAL_STATUS: PilotStatusSnapshot = {
  state: 'idle',
  ownerVerified: false,
  actionsRemaining: 0,
  piiRedactedCount: 0,
  activeAppLabel: '',
};

const DOUBLE_ESC_WINDOW_MS = 600;

export function usePilotState() {
  const [status, setStatus] = useState<PilotStatusSnapshot>(INITIAL_STATUS);
  const [expanded, setExpanded] = useState<boolean>(false);
  const [query, setQuery] = useState<string>('');
  const [pairingTicket, setPairingTicket] = useState<string | null>(null);
  const lastEscRef = useRef<number>(0);

  const refresh = useCallback(async (signal?: AbortSignal) => {
    const next = await fetchPilotStatus(signal);
    if (next) {
      setStatus(next);
    }
  }, []);

  const haltNow = useCallback(async () => {
    setStatus((prev) => ({ ...prev, state: 'halted_by_user' }));
    const next = await triggerKillSwitch();
    if (next) {
      setStatus(next);
    }
  }, []);

  const executeQuery = useCallback(async () => {
    const next = await dispatchPilotAction({ targetQuery: query });
    if (next) {
      setStatus(next);
      setQuery('');
    }
  }, [query]);

  const requestPairing = useCallback(async () => {
    const ticket = await issuePairingTicket('nuxiva-edge');
    if (ticket) {
      setPairingTicket(ticket);
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    void refresh(controller.signal);
    return () => controller.abort();
  }, [refresh]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') {
        return;
      }
      const now = Date.now();
      if (now - lastEscRef.current <= DOUBLE_ESC_WINDOW_MS) {
        lastEscRef.current = 0;
        void haltNow();
        return;
      }
      lastEscRef.current = now;
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [haltNow]);

  return {
    status,
    expanded,
    setExpanded,
    query,
    setQuery,
    pairingTicket,
    haltNow,
    executeQuery,
    requestPairing,
  };
}
