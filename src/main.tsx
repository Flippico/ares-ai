import '@flippico/design-system/themes/whitelabel.css';
import './app.css';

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
    <FlpBrand
      document
      tenant={brand.tenant}
      name={brand.name}
      theme={theme}
      controlSize="small"
      accent={brand[theme].accent}
      onAccent={brand[theme].onAccent}
      font={brand.font}
      radius={brand.radius}
    >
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
