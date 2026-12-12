import { useCallback, useEffect, useRef, useState } from 'react';
import { cancelSession, commitSession, discoverHosts, loadPlaces, sessionStatus, startSession } from './api';
import type { AccessInput, DiscoveredHost, FinishInput, Floor, Room, Selection, StepId, WizardResult, WizardStatus } from './types';

const POLL_MS = 700;

const EMPTY_ACCESS: AccessInput = { host: '', port: '', user: '', password: '', allowBasic: false };
const EMPTY_FINISH: FinishInput = { name: '', roomId: '', retention: 15, record: true, enabled: true, consent: false };

export function defaultSelection(result: WizardResult): Selection {
  const main = result.streams.find((s) => s.role === 'main') ?? result.streams[0];
  const sub = result.streams.find((s) => s.role === 'sub');
  return { main: main?.token ?? '', sub: sub?.token ?? '' };
}

export function useWizard(onDone: () => void) {
  const [step, setStep] = useState<StepId>('find');
  const [access, setAccess] = useState<AccessInput>(EMPTY_ACCESS);
  const [hosts, setHosts] = useState<readonly DiscoveredHost[]>([]);
  const [scanning, setScanning] = useState(false);
  const [scanned, setScanned] = useState(false);
  const [status, setStatus] = useState<WizardStatus | null>(null);
  const [selection, setSelection] = useState<Selection>({ main: '', sub: '' });
  const [finish, setFinish] = useState<FinishInput>(EMPTY_FINISH);
  const [rooms, setRooms] = useState<readonly Room[]>([]);
  const [floors, setFloors] = useState<readonly Floor[]>([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const session = useRef('');
  const committed = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const stopPolling = useCallback(() => {
    if (timer.current !== null) {
      clearTimeout(timer.current);
      timer.current = null;
    }
  }, []);

  const release = useCallback(() => {
    stopPolling();
    const id = session.current;
    session.current = '';
    if (id !== '' && !committed.current) {
      void cancelSession(id);
    }
  }, [stopPolling]);

  useEffect(() => {
    void loadPlaces().then((res) => {
      if (res.ok) {
        setRooms(res.data.rooms ?? []);
        setFloors(res.data.floors ?? []);
      }
    });
    return release;
  }, [release]);

  const scan = useCallback(async () => {
    setScanning(true);
    setError('');
    const res = await discoverHosts();
    setScanning(false);
    setScanned(true);
    if (res.ok) {
      setHosts(res.data.found ?? []);
    } else {
      setError(res.code);
    }
  }, []);

  const pick = useCallback((host: string) => {
    setAccess((prev) => ({ ...prev, host }));
    setError('');
    setStep('access');
  }, []);

  const patchAccess = useCallback((patch: Partial<AccessInput>) => setAccess((prev) => ({ ...prev, ...patch })), []);
  const patchFinish = useCallback((patch: Partial<FinishInput>) => setFinish((prev) => ({ ...prev, ...patch })), []);

  const poll = useCallback(
    async (id: string) => {
      const res = await sessionStatus(id);
      if (session.current !== id) {
        return;
      }
      if (!res.ok) {
        setError(res.code);
        setStep('access');
        release();
        return;
      }
      setStatus(res.data);
      if (res.data.state === 'running') {
        timer.current = setTimeout(() => void poll(id), POLL_MS);
        return;
      }
      if (res.data.state === 'done' && res.data.result) {
        const result = res.data.result;
        setSelection(defaultSelection(result));
        setFinish((prev) => ({ ...prev, name: prev.name || result.device.model || result.host }));
        setStep('streams');
        return;
      }
      setError(res.data.error || 'cam.response.invalid');
      setStep('access');
      release();
    },
    [release],
  );

  const analyze = useCallback(async () => {
    setError('');
    setBusy(true);
    release();
    const res = await startSession(access);
    setBusy(false);
    if (!res.ok) {
      setError(res.code);
      return;
    }
    session.current = res.data.id;
    committed.current = false;
    setAccess((prev) => ({ ...prev, password: '' }));
    setStatus(null);
    setStep('analyze');
    void poll(res.data.id);
  }, [access, poll, release]);

  const back = useCallback(() => {
    setError('');
    if (step === 'finish') {
      setStep('streams');
    } else if (step === 'streams' || step === 'analyze') {
      release();
      setStep('access');
    } else if (step === 'access') {
      setStep('find');
    }
  }, [release, step]);

  const submit = useCallback(async () => {
    setBusy(true);
    setError('');
    const res = await commitSession(session.current, selection, finish);
    setBusy(false);
    if (!res.ok) {
      setError(res.code);
      return;
    }
    committed.current = true;
    session.current = '';
    onDone();
  }, [finish, onDone, selection]);

  return {
    step,
    setStep,
    access,
    patchAccess,
    hosts,
    scanning,
    scanned,
    scan,
    pick,
    status,
    selection,
    setSelection,
    finish,
    patchFinish,
    rooms,
    floors,
    error,
    busy,
    analyze,
    back,
    submit,
    release,
  };
}

export type WizardApi = ReturnType<typeof useWizard>;
