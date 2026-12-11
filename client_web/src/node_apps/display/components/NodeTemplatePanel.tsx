import React, { useEffect, useMemo, useState } from 'react';
import { ControlScope } from '../../console/data/nodeConsoleApi';
import { SettingsPanel } from '../../shared/components/SettingsPanel';
import { SettingSpec } from '../../shared/data/schema';
import { useNodeSettings } from '../../shared/hooks/useNodeSettings';
import { TemplateLibrary, fetchLibrary } from '../../../core_apps/templates/data/templateApi';

type Translate = (key: string, params?: Record<string, string | number>) => string;

interface Props {
  readonly nodeId: string;
  readonly scope: ControlScope;
  readonly t: Translate;
}

const KEY = 'NUXIVA_DISPLAY_TEMPLATE';
const CUSTOM = 'custom:';

export const NodeTemplatePanel: React.FC<Props> = ({ nodeId, scope, t }) => {
  const [library, setLibrary] = useState<TemplateLibrary | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    fetchLibrary(controller.signal)
      .then(setLibrary)
      .catch(() => undefined);
    return () => controller.abort();
  }, []);

  const names = useMemo(() => new Map((library?.custom ?? []).map((c) => [`${CUSTOM}${c.id}`, c.name])), [library]);
  const specs = useMemo<readonly SettingSpec[]>(() => {
    const builtin = (library?.builtin ?? []).filter((b) => b !== 'personale');
    const fallback = library?.default || builtin[0] || 'futuristico';
    return [{ key: KEY, kind: 'choice', options: [...builtin, ...names.keys()], fallback }];
  }, [library, names]);
  const state = useNodeSettings(nodeId, scope, specs);

  const translate = useMemo<Translate>(
    () => (key, params) => {
      if (key === `setting_${KEY}`) return t('template_node_label');
      if (key === `setting_${KEY}_hint`) return t('template_node_hint');
      const prefix = `option_${KEY}_`;
      if (key.startsWith(prefix)) {
        const option = key.slice(prefix.length);
        return names.get(option) ?? t(`template_option_${option}`);
      }
      return t(key, params);
    },
    [t, names],
  );

  return <SettingsPanel title={t('template_node_title')} specs={specs} state={state} t={translate} />;
};
