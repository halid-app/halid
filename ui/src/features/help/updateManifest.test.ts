// @vitest-environment node
// The updater's manifest (NFR-DIST-02, scripts/update-manifest.mjs): each
// install finds its own kind of update. The updater looks for
// `{os}-{arch}-{installer}` first, then `{os}-{arch}`, so a bare
// `linux-x86_64` would hand a .deb install the AppImage.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, it } from 'vitest';

it('gives the AppImage and the .deb each their own update', () => {
  const dist = mkdtempSync(join(tmpdir(), 'halid-manifest-'));
  try {
    const bundles = [
      'Halid.app.tar.gz',
      'Halid_0.2.0_x64-setup.exe',
      'Halid_0.2.0_amd64.AppImage',
      'Halid_0.2.0_amd64.deb',
    ];
    for (const file of bundles) {
      writeFileSync(join(dist, file), '');
      writeFileSync(join(dist, `${file}.sig`), `signature of ${file}\n`);
    }
    execFileSync('node', ['scripts/update-manifest.mjs', '0.2.0', 'v0.2.0', dist], { stdio: 'pipe' });
    const { platforms } = JSON.parse(readFileSync(join(dist, 'latest.json'), 'utf8'));
    const signed = Object.fromEntries(
      Object.entries(platforms as Record<string, { signature: string }>).map(([k, v]) => [k, v.signature]),
    );
    expect(signed).toEqual({
      'darwin-aarch64': 'signature of Halid.app.tar.gz',
      'darwin-x86_64': 'signature of Halid.app.tar.gz',
      'windows-x86_64': 'signature of Halid_0.2.0_x64-setup.exe',
      'linux-x86_64-appimage': 'signature of Halid_0.2.0_amd64.AppImage',
      'linux-x86_64-deb': 'signature of Halid_0.2.0_amd64.deb',
    });
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});
