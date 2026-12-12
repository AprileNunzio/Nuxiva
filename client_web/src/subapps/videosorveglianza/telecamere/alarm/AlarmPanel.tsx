import { useCallback, useEffect, useState } from 'react';
import { ShieldAlert, Trash2 } from 'lucide-react';
import { useScopedI18n } from '../../../../shared/i18n/useScopedI18n';
import { buildRule, loadScene, saveMode, saveRules } from './api';
import { KINDS, MODES, type AlarmKind, type ArmMode, type SceneRule } from './types';

interface Props {
  readonly cameras: readonly { readonly id: string; readonly name: string }[];
}

const FIELD =
  'w-full rounded-xl border border-outline-variant bg-surface-container-high px-3 py-2 text-sm text-on-surface outline-none focus:border-primary';

export function AlarmPanel({ cameras }: Props) {
  const { t } = useScopedI18n('subapps/videosorveglianza/telecamere/alarm');
  const [mode, setMode] = useState<ArmMode>('disarmed');
  const [rules, setRules] = useState<readonly SceneRule[]>([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [kind, setKind] = useState<AlarmKind>('person');
  const [camera, setCamera] = useState('');
  const [text, setText] = useState('');
  const [emptyOnly, setEmptyOnly] = useState(false);
  const [cooldown, setCooldown] = useState(60);

  const refresh = useCallback(async () => {
    const res = await loadScene();
    if (res.ok && res.data) {
      setMode(res.data.mode);
      setRules(res.data.rules);
      setError('');
    } else {
      setError(res.code);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const changeMode = async (next: ArmMode) => {
    setBusy(true);
    const res = await saveMode(next);
    setBusy(false);
    if (res.ok) {
      setMode(next);
      setError('');
    } else {
      setError(res.code);
    }
  };

  const commit = async (next: readonly SceneRule[]) => {
    setBusy(true);
    const res = await saveRules(next);
    setBusy(false);
    if (res.ok && res.data) {
      setRules(res.data.rules);
      setError('');
    } else {
      setError(res.code);
    }
  };

  const addRule = async () => {
    const cameraName = cameras.find((c) => `c-${c.id}` === camera)?.name ?? t('all_cameras');
    const label = `${t(`kind_${kind}`)} · ${cameraName}`;
    const rule = buildRule({ kind, camera, text, emptyOnly, cooldown }, label);
    await commit([...rules.filter((r) => r.id !== rule.id), rule]);
  };

  const toggle = (id: string) => commit(rules.map((r) => (r.id === id ? { ...r, enabled: !r.enabled } : r)));
  const remove = (id: string) => commit(rules.filter((r) => r.id !== id));

  const errorKey = `err_${error.replace(/\./g, '_')}`;
  const translated = t(errorKey);
  const message = translated === errorKey ? t('err_generic') : translated;

  return (
    <section className="mb-6 flex flex-col gap-4 rounded-2xl border border-outline-variant/60 bg-surface-container p-4 sm:p-5" aria-labelledby="cam-alarm-title">
      <div className="flex items-center gap-2">
        <ShieldAlert className="h-4 w-4 text-primary" />
        <h2 id="cam-alarm-title" className="text-sm font-bold text-on-surface">
          {t('title')}
        </h2>
      </div>
      {error !== '' && (
        <div role="alert" className="rounded-xl border border-error/40 bg-error/10 px-3 py-2 text-xs text-error">
          {message}
        </div>
      )}
      <div role="radiogroup" aria-label={t('mode')} className="flex flex-wrap gap-2">
        {MODES.map((m) => (
          <button
            key={m}
            type="button"
            role="radio"
            aria-checked={mode === m}
            disabled={busy}
            onClick={() => void changeMode(m)}
            className={`rounded-xl border px-3 py-1.5 text-xs font-semibold ${mode === m ? 'border-primary bg-primary text-on-primary' : 'border-outline-variant text-on-surface hover:bg-surface-container-high'}`}
          >
            {t(`mode_${m}`)}
          </button>
        ))}
      </div>
      {rules.length === 0 ? (
        <p className="text-xs text-on-surface-variant">{t('no_rules')}</p>
      ) : (
        <ul className="flex flex-col gap-2">
          {rules.map((r) => (
            <li key={r.id} className="flex items-center justify-between gap-3 rounded-xl border border-outline-variant/60 px-3 py-2">
              <label className="flex min-w-0 items-center gap-2 text-xs text-on-surface">
                <input type="checkbox" checked={r.enabled} disabled={busy} onChange={() => void toggle(r.id)} />
                <span className="truncate font-semibold">{r.name}</span>
              </label>
              <button type="button" disabled={busy} onClick={() => void remove(r.id)} aria-label={t('remove')} className="rounded-lg p-1.5 text-on-surface-variant hover:bg-surface-container-high">
                <Trash2 className="h-4 w-4" />
              </button>
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex flex-col gap-3 border-t border-outline-variant/40 pt-4"
        onSubmit={(e) => {
          e.preventDefault();
          void addRule();
        }}
      >
        <div className="os-tiles [--tile-min:12rem]">
          <div>
            <label className="mb-1 block text-xs font-semibold text-on-surface-variant" htmlFor="cam-alarm-kind">
              {t('field_kind')}
            </label>
            <select id="cam-alarm-kind" value={kind} onChange={(e) => setKind(e.target.value as AlarmKind)} className={FIELD}>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(`kind_${k}`)}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="mb-1 block text-xs font-semibold text-on-surface-variant" htmlFor="cam-alarm-cam">
              {t('field_camera')}
            </label>
            <select id="cam-alarm-cam" value={camera} onChange={(e) => setCamera(e.target.value)} className={FIELD}>
              <option value="">{t('all_cameras')}</option>
              {cameras.map((c) => (
                <option key={c.id} value={`c-${c.id}`}>
                  {c.name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="mb-1 block text-xs font-semibold text-on-surface-variant" htmlFor="cam-alarm-text">
              {t('field_text')}
            </label>
            <input id="cam-alarm-text" type="text" maxLength={400} value={text} onChange={(e) => setText(e.target.value)} placeholder={t('text_hint')} className={FIELD} />
          </div>
          <div>
            <label className="mb-1 block text-xs font-semibold text-on-surface-variant" htmlFor="cam-alarm-cd">
              {t('field_cooldown')}
            </label>
            <input id="cam-alarm-cd" type="number" min={0} max={86400} value={cooldown} onChange={(e) => setCooldown(Number(e.target.value) || 0)} className={FIELD} />
          </div>
        </div>
        <label className="flex items-center gap-2 text-xs text-on-surface">
          <input type="checkbox" checked={emptyOnly} onChange={(e) => setEmptyOnly(e.target.checked)} />
          <span>{t('empty_only')}</span>
        </label>
        <div className="flex justify-end">
          <button type="submit" disabled={busy} className="rounded-xl bg-primary px-4 py-2 text-xs font-bold text-on-primary shadow-sm hover:opacity-90 disabled:opacity-50">
            {t('add')}
          </button>
        </div>
      </form>
    </section>
  );
}
