import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { ErrorBoundary } from './components/ErrorBoundary';
import { initApiAuth, getPreviewSessionError } from './api/client';
import { useWorkspaceStore } from './store/workspaceStore';
import { configureLocalMonaco } from './utils/monacoSetup';
import { initTheme } from './utils/theme';
import './index.css';

async function bootstrap() {
  initTheme();
  configureLocalMonaco();
  await initApiAuth();
  const sessionErr = getPreviewSessionError();
  if (sessionErr) {
    useWorkspaceStore.setState({ error: sessionErr });
  }
  ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
    <React.StrictMode>
      <ErrorBoundary>
        <App />
      </ErrorBoundary>
    </React.StrictMode>
  );
}

bootstrap();
