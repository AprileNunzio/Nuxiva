import React, { useEffect, useState } from 'react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { AppFrame, Loading, OSFilterTabs, Stat, StatRow, Unreachable } from '../shared/kit';
import { useResource } from '../shared/useResource';
import { anatomyUrl, catalogUrl } from './api';
import { AnatomyTab } from './components/AnatomyTab';
import { CatalogTab } from './components/CatalogTab';
import { CreateTab } from './components/CreateTab';
import { ProvidersTab } from './components/ProvidersTab';
import { AnatomySnapshot, Catalog } from './types';

export const View: React.FC = () => {
  const { t } = useScopedI18n('core_apps/algorithms');
  const { data, error, loading, reload } = useResource<Catalog>(catalogUrl, 20000);
  const { data: fetchedAnatomy, reload: reloadAnatomy } = useResource<AnatomySnapshot>(anatomyUrl, 30000);
  const [anatomy, setAnatomy] = useState<AnatomySnapshot | null>(null);
  const [tab, setTab] = useState('anatomy');

  useEffect(() => {
    if (fetchedAnatomy) {
      setAnatomy(fetchedAnatomy);
    }
  }, [fetchedAnatomy]);

  if (loading && !data && !anatomy) {
    return <Loading label={t('loading')} />;
  }
  if (!data && !anatomy) {
    return <Unreachable label={t(error ? 'unreachable' : 'loading')} />;
  }

  const skills = data ? data.entries.filter((entry) => entry.kind === 'skill') : [];
  const uses = skills.reduce((sum, entry) => sum + (entry.uses ?? 0), 0);

  const handleReload = () => {
    reload();
    reloadAnatomy();
  };

  return (
    <AppFrame title={t('title')} description={t('description')} onReload={handleReload}>
      <StatRow>
        <Stat label={t('stat_anatomy_slots')} value={anatomy?.counts.slots ?? 0} tone="emerald" />
        <Stat label={t('stat_anatomy_algos')} value={anatomy?.counts.algorithms ?? 0} tone="purple" />
        <Stat label={t('stat_anatomy_custom')} value={anatomy?.counts.custom_selections ?? 0} tone="amber" />
        <Stat label={t('stat_skills')} value={data?.counts.skill ?? 0} />
        <Stat label={t('stat_uses')} value={uses} tone="emerald" />
        <Stat
          label={t('stat_errors')}
          value={(data?.errors.length ?? 0) + (anatomy?.counts.errors ?? 0)}
          tone={(data?.errors.length ?? 0) + (anatomy?.counts.errors ?? 0) ? 'rose' : 'slate'}
        />
      </StatRow>
      <OSFilterTabs
        ariaLabel={t('title')}
        selected={tab}
        onSelect={setTab}
        options={[
          { id: 'anatomy', label: t('tab_anatomy'), count: anatomy?.counts.algorithms },
          { id: 'providers', label: t('tab_providers') },
          { id: 'catalog', label: t('tab_catalog'), count: data?.entries.length },
          { id: 'create', label: t('tab_create') }
        ]}
      />
      {tab === 'anatomy' ? (
        anatomy ? (
          <AnatomyTab anatomy={anatomy} t={t} onUpdated={setAnatomy} />
        ) : (
          <Loading label={t('loading')} />
        )
      ) : tab === 'providers' ? (
        anatomy ? (
          <ProvidersTab anatomy={anatomy} t={t} onUpdated={setAnatomy} />
        ) : (
          <Loading label={t('loading')} />
        )
      ) : tab === 'catalog' && data ? (
        <CatalogTab catalog={data} t={t} onChanged={reload} />
      ) : data ? (
        <CreateTab
          categories={data.categories}
          canGenerate={data.generate}
          t={t}
          onCreated={() => {
            reload();
            setTab('catalog');
          }}
        />
      ) : (
        <Loading label={t('loading')} />
      )}
    </AppFrame>
  );
};

export default View;
