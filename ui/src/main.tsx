import React, { Suspense, lazy } from 'react';
import ReactDOM from 'react-dom/client';
import { ErrorBoundary } from './components/ErrorBoundary';
import { LanguageProvider } from './i18n/LanguageContext';
import './styles/index.css';

const App = lazy(() => import('./App'));
const FloatingPopoverApp = lazy(() =>
  import('./components/FloatingPopoverApp').then((m) => ({ default: m.FloatingPopoverApp }))
);

const popoverParam = new URLSearchParams(window.location.search).get('popover');
const popoverKind =
  popoverParam === 'media' ||
  popoverParam === 'downloads' ||
  popoverParam === 'hid' ||
  popoverParam === 'password' ||
  popoverParam === 'omnibox'
    ? popoverParam
    : null;

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <ErrorBoundary>
      <LanguageProvider>
        <Suspense fallback={null}>
          {popoverKind ? <FloatingPopoverApp kind={popoverKind} /> : <App />}
        </Suspense>
      </LanguageProvider>
    </ErrorBoundary>
  </React.StrictMode>
);
