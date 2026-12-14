import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// Same data the app gets from shell/instance.rs (default instance).
const file = JSON.parse(readFileSync(join(import.meta.dirname, '../../../instances/uni-koeln.json'), 'utf8'));
globalThis.Ilion = {
  instance: {
    host: file.host,
    base: file.basePath,
    loginPath: file.basePath + file.loginPath,
    startupPath: file.basePath + file.startupPath,
    titleSuffix: file.titleSuffix,
  },
};
await import('./ilion.js');
await import('./notice.js');
