// A release's notes from CHANGELOG.md (#182): its section as Knope wrote it,
// the version heading left out and the others one level up, as Knope's own
// release notes are. For the GitHub release and the updater's manifest.
//   node scripts/changelog-section.mjs <version> [CHANGELOG.md]
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const [version, file = fileURLToPath(new URL('../../CHANGELOG.md', import.meta.url))] = process.argv.slice(2);
if (!version) {
  console.error('usage: changelog-section.mjs <version> [CHANGELOG.md]');
  process.exit(2);
}
const lines = readFileSync(file, 'utf8').split('\n');
const start = lines.findIndex((l) => l.startsWith(`## ${version} (`) || l === `## ${version}`);
if (start < 0) {
  console.error(`CHANGELOG.md has no section for ${version}`);
  process.exit(1);
}
const end = lines.findIndex((l, i) => i > start && l.startsWith('## '));
const section = lines.slice(start + 1, end < 0 ? undefined : end);
console.log(
  section
    .map((l) => (/^#{3,} /.test(l) ? l.slice(1) : l))
    .join('\n')
    .trim(),
);
