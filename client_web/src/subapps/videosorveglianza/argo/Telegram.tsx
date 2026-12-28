import React, { useState } from 'react';
import { useScopedI18n } from '../../../shared/i18n/useScopedI18n';
import type { ArgoSettings, SettingsPatch } from './types';

interface TelegramProps {
  readonly settings: ArgoSettings;
  readonly disabled: boolean;
  readonly onSave: (patch: SettingsPatch) => Promise<void>;
}

export function Telegram({ settings, disabled, onSave }: TelegramProps) {
  const { t } = useScopedI18n('subapps/videosorveglianza/argo');
  const [token, setToken] = useState('');
  const [chat, setChat] = useState(settings.telegram.chat);
  const field = 'rounded-xl border border-outline-variant/60 bg-surface px-3 py-2 text-sm';

  const save = () => {
    const patch: SettingsPatch = { telegram_chat: chat.trim() };
    if (token.trim()) patch.telegram_token = token.trim();
    void onSave(patch).then(() => setToken(''));
  };

  return (
    <section className="flex flex-col gap-3 rounded-2xl border border-outline-variant/60 bg-surface-container p-4">
      <label className="flex items-center justify-between gap-3 text-sm font-bold">
        <span>{t('telegram')}</span>
        <input
          type="checkbox"
          className="h-5 w-5 accent-primary"
          disabled={disabled}
          checked={settings.telegram.enabled}
          onChange={(e) => void onSave({ telegram_enabled: e.target.checked })}
        />
      </label>
      <label className="flex flex-col gap-1 text-xs">
        <span>{t('telegram_token')}</span>
        <input
          type="password"
          autoComplete="off"
          spellCheck={false}
          className={field}
          disabled={disabled}
          value={token}
          placeholder={settings.telegram.configured ? t('telegram_token_saved') : ''}
          onChange={(e) => setToken(e.target.value)}
        />
      </label>
      <label className="flex flex-col gap-1 text-xs">
        <span>{t('telegram_chat')}</span>
        <input className={field} inputMode="numeric" disabled={disabled} value={chat} onChange={(e) => setChat(e.target.value)} />
      </label>
      <p className="text-xs text-outline">{t('telegram_hint')}</p>
      <button type="button" disabled={disabled} onClick={save} className="self-start rounded-xl bg-primary px-4 py-2 text-sm font-semibold text-on-primary">
        {t('telegram_save')}
      </button>
    </section>
  );
}
