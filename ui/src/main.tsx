import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { ErrorBoundary } from './components/ErrorBoundary';
import { FloatingPopoverApp } from './components/FloatingPopoverApp';
import { LanguageProvider } from './i18n/LanguageContext';
import './styles/index.css';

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
        {popoverKind ? <FloatingPopoverApp kind={popoverKind} /> : <App />}
      </LanguageProvider>
    </ErrorBoundary>
  </React.StrictMode>
);
