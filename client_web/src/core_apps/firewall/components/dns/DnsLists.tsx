import React, { FormEvent, useState } from 'react';
import { ListChecks } from 'lucide-react';
import { Btn, Field, List, Panel, Pill, Row, inputClass } from '../../../shared/kit';
import { addDnsList, removeDnsList } from '../../api';
import { DnsStatus } from '../../types';
import { Run, Translate } from '../shared';
import { compact, presetKey } from './format';

interface Props {
  readonly status: DnsStatus;
  readonly busy: boolean;
  readonly lang: string;
  readonly t: Translate;
  readonly run: Run;
}

const CATEGORIES = ['custom', 'ads', 'trackers', 'malware', 'phishing'] as const;

export const DnsLists: React.FC<Props> = ({ status, busy, lang, t, run }) => {
  const [url, setUrl] = useState('');
  const [category, setCategory] = useState<(typeof CATEGORIES)[number]>('custom');
  const active = new Map(status.config.lists.map((item) => [item.id, item]));
  const custom = status.config.lists.filter((item) => !status.presets.some((preset) => preset.id === item.id));

  const add = (body: Record<string, string>) => void run(() => addDnsList(body), 'firewall_dns_failed');
  const remove = (id: string) => void run(() => removeDnsList(id), 'firewall_dns_failed');

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (url.trim()) {
      add({ url: url.trim(), category });
      setUrl('');
    }
  };

  return (
    <Panel title={t('dns_lists_title')} icon={<ListChecks className="h-4 w-4 text-primary" aria-hidden="true" />}>
      <p className="mb-3 text-xs text-on-surface-variant">{t('dns_lists_hint')}</p>
      <List>
        {status.presets.map((preset) => {
          const current = active.get(preset.id);
          return (
            <Row
              key={preset.id}
              actions={
                current ? (
                  <>
                    <Btn tone="cyan" busy={busy} onClick={() => add({ preset: preset.id })}>{t('dns_list_refresh')}</Btn>
                    <Btn tone="slate" busy={busy} onClick={() => remove(preset.id)}>{t('dns_list_remove')}</Btn>
                  </>
                ) : (
                  <Btn tone="emerald" busy={busy} onClick={() => add({ preset: preset.id })}>{t('dns_list_add')}</Btn>
                )
              }
            >
              <b>{t(presetKey(preset.id))}</b>
              <span className="ml-2">
                <Pill tone={current ? 'emerald' : 'slate'}>{current ? t('dns_list_on', { n: compact(current.entries, lang) }) : t('dns_list_off')}</Pill>
              </span>
              <p className="text-[11px] text-on-surface-variant">{t(`dns_cat_${preset.category}`)}</p>
            </Row>
          );
        })}
        {custom.map((item) => (
          <Row key={item.id} actions={<Btn tone="slate" busy={busy} onClick={() => remove(item.id)}>{t('dns_list_remove')}</Btn>}>
            <b>{t(`dns_cat_${item.category}`)}</b>
            <span className="ml-2 font-mono text-[11px] text-on-surface-variant">{new URL(item.url, 'https://invalid.example').hostname}</span>
            <span className="ml-2"><Pill tone="emerald">{t('dns_list_on', { n: compact(item.entries, lang) })}</Pill></span>
          </Row>
        ))}
      </List>
      <form onSubmit={submit} className="mt-4 grid gap-2 cq-lg:grid-cols-[1fr_auto_auto]">
        <Field label={t('dns_custom_label')}>
          <input className={inputClass} value={url} onChange={(event) => setUrl(event.target.value)} placeholder="https://" inputMode="url" autoComplete="off" />
        </Field>
        <Field label={t('dns_custom_category')}>
          <select className={inputClass} value={category} onChange={(event) => setCategory(event.target.value as (typeof CATEGORIES)[number])}>
            {CATEGORIES.map((item) => (
              <option key={item} value={item}>{t(`dns_cat_${item}`)}</option>
            ))}
          </select>
        </Field>
        <div className="flex items-end">
          <Btn type="submit" tone="cyan" busy={busy} disabled={!url.trim()}>{t('dns_list_add')}</Btn>
        </div>
      </form>
    </Panel>
  );
};
