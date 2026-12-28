import React from 'react';
import { ShieldAlert, ShieldCheck, Square, Sparkles, Lock, EyeOff, QrCode } from 'lucide-react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { usePilotState } from './usePilotState';
import './pilotHud.css';

export const PilotHudView: React.FC = () => {
  const { t } = useScopedI18n('features/pilot_hud');
  const {
    status,
    expanded,
    setExpanded,
    query,
    setQuery,
    pairingTicket,
    haltNow,
    executeQuery,
    requestPairing,
  } = usePilotState();

  const statusKey = `pilot.state.${status.state}`;
  const isActive = status.state === 'active';

  return (
    <aside className="pilot-hud-root" aria-label={t('pilot.hud.aria_label')}>
      <div className="pilot-hud-bar">
        <button
          type="button"
          className={`pilot-orb-btn ${isActive ? 'pilot-orb-active' : ''}`}
          onClick={() => setExpanded((v) => !v)}
          aria-expanded={expanded}
          title={t('pilot.orb.hint')}
        >
          <Sparkles className="pilot-icon" aria-hidden="true" />
          <span className="pilot-orb-label">{t(statusKey)}</span>
        </button>

        <button
          type="button"
          className="pilot-stop-btn"
          onClick={() => void haltNow()}
          aria-label={t('pilot.stop.aria_label')}
        >
          <Square className="pilot-icon-sm" aria-hidden="true" />
          <span>{t('pilot.stop.button')}</span>
        </button>
      </div>

      {expanded && (
        <section className="pilot-panel" aria-label={t('pilot.panel.title')}>
          <header className="pilot-panel-header">
            <h2 className="pilot-panel-title">{t('pilot.panel.title')}</h2>
            <span className="pilot-badge">
              {status.ownerVerified ? (
                <ShieldCheck className="pilot-icon-sm" aria-hidden="true" />
              ) : (
                <ShieldAlert className="pilot-icon-sm" aria-hidden="true" />
              )}
              {t(status.ownerVerified ? 'pilot.owner.verified' : 'pilot.owner.locked')}
            </span>
          </header>

          <p className="pilot-purpose">{t('pilot.panel.purpose')}</p>

          <div className="pilot-metrics">
            <div className="pilot-metric" title={t('pilot.metrics.budget_hint')}>
              <Lock className="pilot-icon-sm" aria-hidden="true" />
              <span>{t('pilot.metrics.budget', { count: status.actionsRemaining })}</span>
            </div>
            <div className="pilot-metric" title={t('pilot.metrics.redacted_hint')}>
              <EyeOff className="pilot-icon-sm" aria-hidden="true" />
              <span>{t('pilot.metrics.redacted', { count: status.piiRedactedCount })}</span>
            </div>
          </div>

          <form
            className="pilot-form"
            onSubmit={(e) => {
              e.preventDefault();
              void executeQuery();
            }}
          >
            <input
              type="text"
              className="pilot-input"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t('pilot.input.placeholder')}
              aria-label={t('pilot.input.placeholder')}
            />
            <button type="submit" className="pilot-exec-btn">
              {t('pilot.execute.button')}
            </button>
          </form>

          <button
            type="button"
            className="pilot-exec-btn"
            onClick={() => void requestPairing()}
            title={t('pilot.pair.hint')}
          >
            <QrCode className="pilot-icon-sm" aria-hidden="true" />
            <span>{t('pilot.pair.button')}</span>
          </button>

          {pairingTicket && (
            <code className="pilot-hint">{pairingTicket}</code>
          )}

          <p className="pilot-hint">{t('pilot.kill.hint')}</p>
        </section>
      )}
    </aside>
  );
};
