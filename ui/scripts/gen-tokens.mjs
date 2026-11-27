// Generate src/styles/tokens.css (a Tailwind v4 @theme block) from the
// Claude Design handoff tokens in src/styles/design-tokens.json, and the
// high-contrast theme's colours (NFR-ACC-01) from src/styles/high-contrast.json.
// From the same utilities it writes DESIGN.md, the design system as design
// tools read it (Google's DESIGN.md format), with index.css's greys and SPEC
// §10's visual direction. It sits beside package.json, where Impeccable's
// detector looks for it, not at the repository's root.
//   node scripts/gen-tokens.mjs          write tokens.css and DESIGN.md
//   node scripts/gen-tokens.mjs --check  fail if either is out of date
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const repo = fileURLToPath(new URL('../..', import.meta.url));
const src = `${root}src/styles/design-tokens.json`;
const out = `${root}src/styles/tokens.css`;
const t = JSON.parse(readFileSync(src, 'utf8'));
const high = JSON.parse(readFileSync(`${root}src/styles/high-contrast.json`, 'utf8'));

const kebab = (s) => s.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
const px = (v) => (typeof v === 'number' ? `${v}px` : v);
const lines = [];
// Every utility once, under its group's title, for DESIGN.md: [group, name, value].
const theme = [];
let current = 'Black and white';
const add = (name, value) => {
  lines.push(`  --${name}: ${value};`);
  theme.push([current, name, value]);
};
const group = (title) => {
  current = title;
  lines.push('', `  /* ${title} */`);
};

// Only the design palette exists: the default Tailwind colours are removed so
// a stray `bg-blue-500` fails to compile instead of breaking the monochrome rule.
lines.push('  --color-*: initial;');
add('color-black', '#000000');
add('color-white', '#ffffff');

group('Backgrounds: bg-app, bg-panel, bg-raised, bg-hover, bg-selected, bg-field');
const bgNames = { app: 'app', panel: 'panel', raised: 'raised', hover: 'hover', selected: 'selected', input: 'field' };
for (const [k, v] of Object.entries(t.color.bg)) add(`color-${bgNames[k] ?? k}`, v);

group('Lines: border-line-subtle, border-line, border-line-strong, border-line-emphasis');
for (const [k, v] of Object.entries(t.color.line)) add(k === 'default' ? 'color-line' : `color-line-${k}`, v);

group('Text: text-fg, text-fg-secondary … text-fg-disabled');
for (const [k, v] of Object.entries(t.color.text)) add(k === 'primary' ? 'color-fg' : `color-fg-${k}`, v);

group('Accent (focus, active-frame marker, primary actions, non-default values)');
add('color-accent', t.color.accent.default);
add('color-accent-ink', t.color.accent.ink);

group('Film');
add('color-film-base', t.color.film.base);
add('color-film-perforation', t.color.film.perforation);
// `edge`, not `edge-print`: `text-edge-print` is the edge-print type size.
add('color-edge', t.color.film.edgePrint);

group('Surround (the background behind photos)');
for (const [k, v] of Object.entries(t.color.surround)) add(`color-surround-${k}`, v);

group('Frame states');
for (const [state, s] of Object.entries(t.color.state)) {
  add(`color-state-${state}-fg`, s.fg);
  add(`color-state-${state}-bg`, s.bg);
  add(`color-state-${state}-border`, s.border);
}

group('On a photo: crop box, handles, corners, sample rectangles (neutral, never orange)');
add('color-on-photo', t.color.overlay.onPhotoLine);
add('color-on-photo-outline', t.color.overlay.onPhotoOutline);
add('color-crop-dim', t.color.overlay.cropDim);
add('color-thirds', t.color.overlay.thirds);
add('color-region-fill', t.color.overlay.regionFill);

group('The capture as a negative: holder, rebate, sprocket light, edge print');
for (const [k, v] of Object.entries(t.color.capture)) add(`color-capture-${kebab(k)}`, v);

group('Colour hints: the dots on the Lab buttons (never next to a photo)');
for (const [k, v] of Object.entries(t.color.colourHint)) if (k !== 'note') add(`color-hint-${k}`, v);

group('Scope tags (ALL), tooltips, the frame panel');
add('color-scope-tag', t.color.scopeTag.fg);
add('color-scope-tag-border', t.color.scopeTag.border);
for (const [k, v] of Object.entries(t.color.tooltip)) add(`color-tooltip-${k}`, v);
add('color-frame-panel', t.color.framePanel);

group('Export (v7): the blocked box, the chosen job in the queue, progress bars');
add('color-blocked', t.color.export.blockedBorder);
add('color-job-selected', t.color.export.jobSelected);
add('color-progress-fill', t.color.export.progressFill);
add('color-progress-track', t.color.export.progressTrack);

group('Fonts: font-sans, font-mono');
add('font-sans', t.font.sans);
add('font-mono', t.font.mono);

group('Type scale: text-readout-xl, text-label, text-badge …');
// Only the design's sizes exist, as with the colours: a `text-sm` fails to compile.
lines.push('  --text-*: initial;');
const typography = {};
for (const [k, v] of Object.entries(t.type)) {
  const name = `text-${kebab(k)}`;
  // A range such as "0.08em–0.14em" documents a spread; use its lower end.
  const letterSpacing = v.letterSpacing === undefined ? undefined : String(v.letterSpacing).split('–')[0];
  add(name, px(v.size));
  if (v.lineHeight !== undefined) add(`${name}--line-height`, String(v.lineHeight));
  if (v.weight !== undefined) add(`${name}--font-weight`, String(v.weight));
  if (letterSpacing !== undefined) add(`${name}--letter-spacing`, letterSpacing);
  typography[kebab(k)] = {
    fontFamily: t.font[v.family],
    fontSize: px(v.size),
    fontWeight: v.weight,
    lineHeight: v.lineHeight,
    letterSpacing,
  };
}

group('Radius: rounded-badge, rounded-control, rounded-dialog, rounded-hairline');
for (const [k, v] of Object.entries(t.radius)) add(`radius-${k}`, px(v));

group('Shadows: shadow-popover, shadow-toast, shadow-palette, shadow-panel');
for (const [k, v] of Object.entries(t.shadow)) add(`shadow-${kebab(k)}`, v);

group('Fixed sizes: h-header, h-top-bar, h-control, h-keycap, h-hint-line, w-sidebar-default …');
for (const [k, v] of Object.entries(t.size)) {
  if (typeof v === 'object') for (const [k2, v2] of Object.entries(v)) add(`spacing-${kebab(k)}-${kebab(k2)}`, px(v2));
  else add(`spacing-${kebab(k)}`, px(v));
}

group('Export sizes: w-export-dialog, w-queue-panel, w-export-toast, w-indicator-bar, w-export-label');
add('spacing-export-dialog', t.export.dialogWidth);
add('spacing-queue-panel', t.export.queuePanelWidth);
add('spacing-export-toast', t.export.toastWidth);
add('spacing-indicator-bar', t.export.indicatorBarWidth);
add('spacing-export-label', t.export.labelColumn);
add('spacing-queue-offset', t.export.queueOffsetBottom);

// The `space` tokens (2, 4, 6, 8, 12 … 40px) match Tailwind's default 4px
// spacing scale (0.5, 1, 1.5, 2, 3 … 10), so they are used through it directly.

// High contrast: the same names, brighter, while the root says so. The
// utilities read the variables, so nothing else changes.
const contrast = Object.entries(high)
  .filter(([k]) => !k.startsWith('$'))
  .map(([k, v]) => `  --${k}: ${v};`);

const css =
  `/* Generated by scripts/gen-tokens.mjs from design-tokens.json and high-contrast.json. Do not edit. */\n` +
  `@theme {\n${lines.join('\n')}\n}\n\n` +
  `/* High contrast (NFR-ACC-01): Preferences' theme, or the system's contrast setting under Auto. */\n` +
  `:root[data-contrast='high'] {\n${contrast.join('\n')}\n}\n`;

// DESIGN.md: the same utilities, keyed by their names, so `colors.fg-muted` is `text-fg-muted`.
const app = JSON.parse(readFileSync(`${repo}app/tauri.conf.json`, 'utf8'));
const spec = readFileSync(`${repo}SPEC.md`, 'utf8');
const direction = spec.match(/^### Visual direction\n\n([\s\S]*?)\n+^#{1,3} /m)?.[1];
if (!direction) throw new Error('SPEC.md: no "### Visual direction" section (§10) for DESIGN.md’s overview');

// index.css's greys, each with its role from the comment beside it.
const indexCss = readFileSync(`${root}src/styles/index.css`, 'utf8');
const block = indexCss.match(/@theme \{([^}]*)\}/)?.[1] ?? '';
const greys = [...block.matchAll(/--color-([a-z0-9-]+):\s*([^;]+);(?:[ \t]*\/\*\s*(.*?)\s*\*\/)?/g)];
if (!greys.length || greys.length !== block.split('--').length - 1)
  throw new Error('index.css: its @theme block should hold only `--color-<name>: <value>; /* role */` lines');

const named = (prefix) =>
  theme.filter(([, n]) => n.startsWith(prefix)).map(([g, n, v]) => [g, n.slice(prefix.length), v]);
const colours = [
  ...named('color-'),
  ...greys.map(([, n, v, role]) => ['Greys outside design-tokens.json, in index.css', n, v, role]),
];
const byGroup = (entries) => Map.groupBy(entries, ([g]) => g);
const code = (s) => `\`${s}\``;

// A Map keeps its keys' order, where an object puts "1" before "0.5".
const yaml = (o, indent = '') =>
  [...(o instanceof Map ? o : Object.entries(o))]
    .filter(([, v]) => v !== undefined)
    .map(([k, v]) => {
      const key = /^[a-z][a-z0-9-]*$/i.test(k) ? k : JSON.stringify(k);
      return typeof v === 'object'
        ? `${indent}${key}:\n${yaml(v, `${indent}  `)}`
        : `${indent}${key}: ${JSON.stringify(v)}`;
    })
    .join('\n');

const frontmatter = {
  name: app.productName,
  description: app.bundle.shortDescription,
  colors: Object.fromEntries(colours.map(([, n, v]) => [n, v])),
  typography,
  rounded: Object.fromEntries(named('radius-').map(([, n, v]) => [n, v])),
  spacing: new Map(Object.values(t.space).map((v) => [String(v / 4), px(v)])),
};

const md = [
  '---',
  yaml(frontmatter),
  '---',
  '',
  '<!-- Generated by ui/scripts/gen-tokens.mjs from ui/src/styles (design-tokens.json, index.css) and SPEC.md §10. Do not edit: change those and run `just tokens`. -->',
  '',
  `# Design System: ${app.productName}`,
  '',
  '## Overview',
  '',
  'From SPEC.md §10, *Visual direction*:',
  '',
  direction,
  '',
  '## Colors',
  '',
  'Each colour is a Tailwind utility of the same name (`bg-app`, `text-fg-muted`, `border-line-strong`); Tailwind’s own palette is removed. The high-contrast theme (ui/src/styles/high-contrast.json) gives the same names brighter values, so code names a colour, never its value.',
  '',
  ...[...byGroup(colours)].map(
    ([g, es]) => `- **${g}:** ${es.map(([, n, , role]) => code(n) + (role ? ` (${role})` : '')).join(', ')}`,
  ),
  '',
  '## Typography',
  '',
  `Sans: ${t.font.sans} (${code('font-sans')}). Mono: ${t.font.mono} (${code('font-mono')}). Figures: ${code(t.font.numeric)}.`,
  '',
  'Each step is a `text-<step>` utility that sets its size and, where it has them, its weight, line height and letter spacing. Tailwind’s own sizes are removed.',
  '',
  ...Object.entries(t.type).map(
    ([k, v]) =>
      `- ${code(kebab(k))}: ${[v.family, v.transform].filter(Boolean).join(', ')}${v.note ? `. ${v.note}` : ''}`,
  ),
  '',
  '## Layout',
  '',
  `Spacing is Tailwind’s 4px scale, whose steps ${[...frontmatter.spacing.keys()].map(code).join(', ')} are the design’s. Fixed sizes are spacing utilities of their own (${code('h-header')}, ${code('w-sidebar-default')}):`,
  '',
  ...[...byGroup(named('spacing-'))].map(
    ([g, es]) => `- **${g}:** ${es.map(([, n, v]) => `${code(n)} ${v}`).join(', ')}`,
  ),
  '',
  '## Elevation & Depth',
  '',
  'Each shadow is a `shadow-<name>` utility:',
  '',
  ...named('shadow-').map(([, n, v]) => `- ${code(n)}: ${code(v)}`),
  '',
  '## Shapes',
  '',
  `Each radius is a ${code('rounded-<name>')} utility: ${named('radius-')
    .map(([, n]) => code(n))
    .join(', ')}.`,
  '',
  '## Components',
  '',
  'The shared components are in ui/src/ui, each with the design handoff’s `data-component` name. A frame’s state is a badge, its colours `state-<state>-fg`, `-bg` and `-border`:',
  '',
  ...Object.entries(t.color.state).map(
    ([s, v]) =>
      `- ${code(s.toUpperCase())}: a ${v.borderStyle} border${v.textDecoration ? `, ${v.textDecoration}` : ''}`,
  ),
  '',
  "## Do's and Don'ts",
  '',
  ...t.rules.map((r) => `- ${r}`),
  '',
].join('\n');

const outputs = [
  [out, css],
  [`${root}DESIGN.md`, md],
];
if (process.argv.includes('--check')) {
  const stale = outputs.filter(([path, text]) => {
    try {
      return readFileSync(path, 'utf8') !== text;
    } catch {
      return true;
    }
  });
  if (stale.length) {
    console.error(`Out of date: ${stale.map(([p]) => p.slice(repo.length)).join(', ')}. Run \`just tokens\`.`);
    process.exit(1);
  }
  console.log('tokens.css and DESIGN.md are up to date');
} else {
  for (const [path, text] of outputs) {
    writeFileSync(path, text);
    console.log(`wrote ${path}`);
  }
}
