import React, { Suspense, lazy } from 'react';
import { AppShell } from './app_shell/AppShell';
import { AuthGate } from './features/auth_gate';
import { ProfileChooser } from './features/profile_chooser';
import { ErrorToastHost } from './shared/errors/ErrorToastHost';
import { GlobalErrorBoundary } from './shared/errors/GlobalErrorBoundary';
import { I18nProvider } from './shared/i18n/I18nContext';
import { UpdateBanner } from './shared/updates/UpdateBanner';
import { IdentityProvider } from './shared/identity/IdentityContext';
import { ThemeProvider } from './shared/theme/ThemeContext';

const Workbench = lazy(() => import('./apps/repair_workbench/View'));
const DioramaEmbed = lazy(() => import('./apps/diorama/DioramaEmbed'));

function ApplicationSurface() {
  if (window.location.pathname === '/diorama-stage') return <Suspense fallback={null}><DioramaEmbed /></Suspense>;
  if (window.location.pathname === '/repair-workbench') {
    const query = new URLSearchParams(window.location.search);
    return <Suspense fallback={null}><Workbench initialPayload={{
      projectId: query.get('project') || undefined,
      sessionId: query.get('session') || undefined,
      takeover: true,
    }} /></Suspense>;
  }
  return <AuthGate><AppShell /><ProfileChooser /></AuthGate>;
}

export const App: React.FC = () => (
  <ThemeProvider>
    <I18nProvider>
      <IdentityProvider>
        <GlobalErrorBoundary>
          <ApplicationSurface />
        </GlobalErrorBoundary>
        <ErrorToastHost />
        <UpdateBanner />
      </IdentityProvider>
    </I18nProvider>
  </ThemeProvider>
);

export default App;
