import { getVersion } from '@tauri-apps/api/app';
import { useEffect, useState } from 'react';

// It can't change while the app runs, so it is asked for once.
let known: string | undefined;

export function Version() {
  const [version, setVersion] = useState(known);
  useEffect(() => {
    if (known) return;
    getVersion().then(
      (found) => {
        known = found;
        setVersion(found);
      },
      // The app works without it.
      () => undefined,
    );
  }, []);
  return <p className="version">{version && `Version ${version}`}</p>;
}
