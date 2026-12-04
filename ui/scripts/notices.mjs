// The bundles' third-party notices, written at bundle time, not kept in the repository.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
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

/** The crates `halid-app` links on one platform: its normal dependencies, without proc-macros or the workspace's own. */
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
  walk(meta.packages.find((p) => p.name === 'halid-app').id);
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
  const ui = path.join(root, 'ui');
  // As Node finds it: pnpm links a package's dependencies beside it, not at the top of ui/node_modules.
  const locate = (name, from) => {
    for (let dir = from; ; dir = path.dirname(dir)) {
      const found = path.join(dir, 'node_modules', name);
      if (existsSync(path.join(found, 'package.json'))) return realpathSync(found);
      if (path.dirname(dir) === dir) return undefined;
    }
  };
  const found = new Map();
  const walk = (name, from) => {
    const dir = locate(name, from);
    if (!dir || found.has(dir)) return;
    const pkg = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8'));
    const repo = typeof pkg.repository === 'string' ? pkg.repository : pkg.repository?.url;
    found.set(dir, {
      name,
      version: pkg.version,
      licence: typeof pkg.license === 'string' ? pkg.license : (pkg.license?.type ?? 'see its licence file'),
      source: repo ?? pkg.homepage,
      texts: licenceTexts(dir),
    });
    for (const d of Object.keys(pkg.dependencies ?? {})) walk(d, dir);
  };
  const manifest = JSON.parse(readFileSync(path.join(ui, 'package.json'), 'utf8'));
  for (const d of Object.keys(manifest.dependencies ?? {})) walk(d, ui);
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
  'Halid is licensed under MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE). It includes the software below, under the licences shown; the texts the packages carry follow, each once.',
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
