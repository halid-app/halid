// The bundles' third-party notices (#117): every Rust crate the desktop app
// links, on any platform, and every npm package the UI ships, each with its
// licence and the licence files its source carries. Written at bundle time
// (`npm run app:build`), not kept in the repository.
//   node scripts/notices.mjs   ->  ../target/notices/THIRD-PARTY-NOTICES.md
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../..', import.meta.url));
const out = path.join(root, 'target/notices/THIRD-PARTY-NOTICES.md');

/** A package's licence files: LICENSE*, LICENCE*, COPYING*, NOTICE*, as they are in its source. */
function licenceTexts(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => /^(licen[cs]e|copying|notice)/i.test(f))
    .sort()
    .map((f) => ({ file: f, text: readFileSync(path.join(dir, f), 'utf8').trim() }));
}

/** The platforms the app ships for (NFR-PLAT-01). */
const TARGETS = ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu'];

/** The crates `fc-app` links on one platform: its normal dependencies, without proc-macros or the workspace's own. */
function cratesFor(target) {
  const meta = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', target], {
      cwd: root,
      maxBuffer: 1 << 28,
    }),
  );
  const byId = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const seen = new Set();
  const walk = (id) => {
    if (seen.has(id)) return;
    seen.add(id);
    for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) walk(d.pkg);
  };
  walk(meta.packages.find((p) => p.name === 'fc-app').id);
  const workspace = new Set(meta.workspace_members);
  return [...seen]
    .map((id) => byId.get(id))
    .filter((p) => !workspace.has(p.id) && !p.targets.every((t) => t.kind.includes('proc-macro')));
}

/** The crates on any of the platforms. */
function crates() {
  const all = new Map();
  for (const target of TARGETS) for (const p of cratesFor(target)) all.set(p.id, p);
  return [...all.values()].map((p) => {
    const dir = path.dirname(p.manifest_path);
    const texts = licenceTexts(dir);
    if (p.license_file && !texts.some((t) => t.file === path.basename(p.license_file)))
      texts.push({ file: p.license_file, text: readFileSync(path.join(dir, p.license_file), 'utf8').trim() });
    return {
      name: p.name,
      version: p.version,
      licence: p.license ?? 'see its licence file',
      source: p.repository,
      texts,
    };
  });
}

/** The npm packages the UI depends on at run time, and theirs. */
function packages() {
  const modules = path.join(root, 'ui/node_modules');
  const ui = JSON.parse(readFileSync(path.join(root, 'ui/package.json'), 'utf8'));
  const found = new Map();
  const walk = (name) => {
    if (found.has(name)) return;
    const dir = path.join(modules, name);
    if (!existsSync(path.join(dir, 'package.json'))) return;
    const pkg = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8'));
    const repo = typeof pkg.repository === 'string' ? pkg.repository : pkg.repository?.url;
    found.set(name, {
      name,
      version: pkg.version,
      licence: typeof pkg.license === 'string' ? pkg.license : (pkg.license?.type ?? 'see its licence file'),
      source: repo ?? pkg.homepage,
      texts: licenceTexts(dir),
    });
    for (const d of Object.keys(pkg.dependencies ?? {})) walk(d);
  };
  for (const d of Object.keys(ui.dependencies ?? {})) walk(d);
  return [...found.values()];
}

const byName = (a, b) =>
  a.name.localeCompare(b.name) || a.version.localeCompare(b.version, undefined, { numeric: true });

const rust = crates().sort(byName);
const js = packages().sort(byName);

// Each licence text once (many crates carry the same Apache-2.0 text), referred to by number.
const texts = new Map();
const refs = (p) =>
  p.texts.map((t) => {
    const key = t.text.replace(/\s+/g, ' ');
    if (!texts.has(key)) texts.set(key, { n: texts.size + 1, text: t.text, users: [] });
    const entry = texts.get(key);
    entry.users.push(`${p.name} ${p.version}`);
    return `[${entry.n}]`;
  });
const list = (items) =>
  items.map(
    (p) =>
      `- **${p.name} ${p.version}**: ${p.licence}${p.source ? `, ${p.source}` : ''}${p.texts.length ? `. Text ${refs(p).join(', ')}` : ''}`,
  );

const doc = [
  '# Third-party notices',
  '',
  'film-converter is licensed under MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE). It includes the software below, under the licences shown; the texts the packages carry follow, each once.',
  '',
  'rawler, the RAW decoder, is licensed under the LGPL-2.1 and is statically linked into the app.',
  '',
  `## Rust crates (${rust.length})`,
  '',
  ...list(rust),
  '',
  `## JavaScript packages (${js.length})`,
  '',
  ...list(js),
  '',
  '## Licence texts',
  '',
  ...[...texts.values()].flatMap((t) => [
    `### [${t.n}]`,
    '',
    `Used by ${t.users.join(', ')}.`,
    '',
    '```text',
    t.text,
    '```',
    '',
  ]),
].join('\n');

mkdirSync(path.dirname(out), { recursive: true });
writeFileSync(out, `${doc}\n`);
const missing = [...rust, ...js].filter((p) => p.texts.length === 0).map((p) => `${p.name} ${p.version}`);
console.log(`wrote ${out}: ${rust.length} crates, ${js.length} npm packages, ${(doc.length / 1e6).toFixed(1)} MB`);
if (missing.length) console.log(`no licence file in the source of ${missing.length}: ${missing.join(', ')}`);
