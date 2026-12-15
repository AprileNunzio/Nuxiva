import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { NodeConsoleView } from './NodeConsoleView';
import { appRegistry } from '../../app_shell/window_manager/registry';
import { OSIcon3D } from '../../app_shell/OSIcon3D';
import { getScopedString, useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { DetectedPeripheral, NodePeripheralsSection } from './components/NodePeripheralsSection';
import './desktop.css';

function moduleIdFromApp(appId: string): string {
  return appId.startsWith('node_apps/') ? appId.slice('node_apps/'.length) : appId;
}

export const View: React.FC<{ nodeId?: string; initialPayload?: Record<string, unknown> }> = ({ nodeId = '', initialPayload }) => {
  const { lang, t } = useScopedI18n('node_apps/console');
  const initialModule = typeof initialPayload?.module === 'string' ? initialPayload.module : undefined;
  const [presentModules, setPresentModules] = useState<readonly string[] | null>(null);
  const [peripherals, setPeripherals] = useState<readonly DetectedPeripheral[]>([]);
  const [scanning, setScanning] = useState(false);

  const loadPeripherals = useCallback(async () => {
    if (!nodeId) return;
    try {
      setScanning(true);
      const res = await fetch(`/api/v5/mesh/nodes/${encodeURIComponent(nodeId)}/peripherals`, {
        credentials: 'same-origin',
        cache: 'no-store',
      });
      if (!res.ok) return;
      const data = await res.json();
      if (Array.isArray(data.present_modules)) setPresentModules(data.present_modules);
      if (Array.isArray(data.peripherals)) setPeripherals(data.peripherals);
    } finally {
      setScanning(false);
    }
  }, [nodeId]);

  useEffect(() => {
    loadPeripherals();
  }, [loadPeripherals]);

  // Show ONLY node-dedicated apps (never generic 'universal' apps) and hide absent hardware (e.g. Display when no screen is attached).
  const visibleNodeApps = useMemo(() => {
    return appRegistry.filter((app) => {
      if (app.target !== 'node' || app.id === 'node_apps/console') return false;
      if (!presentModules) return true;
      return presentModules.includes(moduleIdFromApp(app.id));
    });
  }, [presentModules]);

  return (
    <div className="node-console-root">
      <NodeConsoleView
        standaloneApps={!initialModule}
        nodeId={nodeId}
        initialName={typeof initialPayload?.name === 'string' ? initialPayload.name : nodeId}
        initialModule={initialModule}
        onBack={() => window.NuxivaOS.openWindow({ appId: 'mesh' })}
        onRenamed={() => {}}
      />
      {!initialModule && (
        <>
          <section className="node-os-apps">
            <div className="node-os-apps-head">
              <h2>{t('modules_label')}</h2>
            </div>
            <div className="node-os-apps-grid">
              {visibleNodeApps.map((app) => (
                <button
                  key={app.id}
                  type="button"
                  className="node-app-tile"
                  onClick={() => window.NuxivaOS.openWindow({ appId: app.id, targetNodeId: nodeId })}
                >
                  <OSIcon3D name={app.name} source={app.iconUrl} />
                  <span>{getScopedString(app.scope, lang, 'title', app.name)}</span>
                </button>
              ))}
            </div>
          </section>

          <NodePeripheralsSection
            nodeId={nodeId}
            lang={lang}
            peripherals={peripherals}
            scanning={scanning}
            onRescan={loadPeripherals}
            onSaved={setPeripherals}
            t={t}
          />
        </>
      )}
    </div>
  );
};
