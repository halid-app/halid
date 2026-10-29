// The updater's manifest (NFR-DIST-02): `latest.json` for a release, made
// from the bundles the release workflow built and their signatures. The app
// looks for it at the latest release's `latest.json` (app/tauri.conf.json).
//   node scripts/update-manifest.mjs <version> <tag> <dist folder> [notes file]
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [version, tag, dist, notesFile] = process.argv.slice(2);
if (!version || !tag || !dist) {
  console.error('usage: update-manifest.mjs <version> <tag> <dist folder> [notes file]');
  process.exit(2);
}
const files = readdirSync(dist);
const url = (file) => `https://github.com/halid-app/halid/releases/download/${tag}/${encodeURIComponent(file)}`;
/** A bundle of this kind that has a signature beside it. */
const signed = (pattern) => files.find((f) => pattern.test(f) && files.includes(`${f}.sig`));
const entry = (file) => ({ signature: readFileSync(join(dist, `${file}.sig`), 'utf8').trim(), url: url(file) });

const platforms = {};
// One universal app for both of macOS's architectures.
const mac = signed(/\.app\.tar\.gz$/);
if (mac) for (const target of ['darwin-aarch64', 'darwin-x86_64']) platforms[target] = entry(mac);
const windows = signed(/-setup\.exe$/);
if (windows) platforms['windows-x86_64'] = entry(windows);
// The .deb updates through the package manager.
const linux = signed(/\.AppImage$/);
if (linux) platforms['linux-x86_64'] = entry(linux);
if (!Object.keys(platforms).length) {
  console.error(`no signed bundles in ${dist}`);
  process.exit(1);
}
const notes = notesFile ? readFileSync(notesFile, 'utf8').trim() : `Halid ${version}`;
const manifest = { version, notes, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(dist, 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`latest.json: Halid ${version} for ${Object.keys(platforms).join(', ')}`);
