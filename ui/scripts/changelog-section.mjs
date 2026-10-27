// A release's notes from CHANGELOG.md (#182, NFR-DIST-02).
//   node scripts/changelog-section.mjs <version> [CHANGELOG.md]
// The GitHub release's: its section as Knope wrote it, the version heading
// left out and the others one level up, as Knope's own release notes are.
//   node scripts/changelog-section.mjs --update <version> [CHANGELOG.md]
// The updater's manifest's: the latest releases up to <version>, headings and
// all, which the app narrows to the ones after the version it runs.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

/** How many releases an update's notes carry: older ones are in the app's What's new once it's updated. */
const UPDATE_RELEASES = 10;

const args = process.argv.slice(2);
const update = args[0] === '--update';
const [version, file = fileURLToPath(new URL('../../CHANGELOG.md', import.meta.url))] = update ? args.slice(1) : args;
if (!version) {
  console.error('usage: changelog-section.mjs [--update] <version> [CHANGELOG.md]');
  process.exit(2);
}
const lines = readFileSync(file, 'utf8').split('\n');
const start = lines.findIndex((l) => l.startsWith(`## ${version} (`) || l === `## ${version}`);
if (start < 0) {
  console.error(`CHANGELOG.md has no section for ${version}`);
  process.exit(1);
}
const headings = lines.flatMap((l, i) => (i > start && l.startsWith('## ') ? [i] : []));
if (update) {
  console.log(
    lines
      .slice(start, headings[UPDATE_RELEASES - 1])
      .join('\n')
      .trim(),
  );
} else {
  console.log(
    lines
      .slice(start + 1, headings[0])
      .map((l) => (/^#{3,} /.test(l) ? l.slice(1) : l))
      .join('\n')
      .trim(),
  );
}
