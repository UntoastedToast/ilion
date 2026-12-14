import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const features = join(import.meta.dirname, '../features');

for (const feature of readdirSync(features)) {
  const dir = join(features, feature, 'fixtures');
  if (!existsSync(dir)) continue;
  for (const f of readdirSync(dir)) test(`${feature}/${f} enthält keine Geheimnisse`, () => {
    const html = readFileSync(join(dir, f), 'utf8');
    expect(html).not.toMatch(/rtoken=[0-9a-f]{8,}/i);
    expect(html).not.toMatch(/PHPSESSID|ilClientId=/i);
    expect(html).not.toMatch(/[\w.+-]+@[\w-]+\.[a-z]{2,}/i);
  });
}
