import '@flippico/design-system/themes/ares.css';
import './app.css';
import './frame.css';
import './lists.css';
import './overview.css';
import './pages.css';
import './tools.css';
import './activity.css';
import './sessions.css';
import './live.css';

import { FlpBrand } from '@flippico/design-system/brand';
import { StrictMode, useSyncExternalStore } from 'react';
import { createRoot } from 'react-dom/client';

import { App } from './App';
import { brand } from './brand';

const darkMode = window.matchMedia('(prefers-color-scheme: dark)');

function subscribe(changed: () => void) {
  darkMode.addEventListener('change', changed);
  return () => darkMode.removeEventListener('change', changed);
}

function Root() {
  const theme = useSyncExternalStore<'light' | 'dark'>(subscribe, () =>
    darkMode.matches ? 'dark' : 'light',
  );
  return (
    <FlpBrand document tenant={brand.tenant} name={brand.name} theme={theme}>
      <App />
    </FlpBrand>
  );
}

const root = document.getElementById('root');
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Root />
    </StrictMode>,
  );
}
