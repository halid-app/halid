// Generate src/styles/tokens.css (a Tailwind v4 @theme block) from the
// Claude Design handoff tokens in src/styles/design-tokens.json, and the
// high-contrast theme's colours (NFR-ACC-01) from src/styles/high-contrast.json.
//   node scripts/gen-tokens.mjs          write tokens.css
//   node scripts/gen-tokens.mjs --check  fail if tokens.css is out of date
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const src = `${root}src/styles/design-tokens.json`;
const out = `${root}src/styles/tokens.css`;
const t = JSON.parse(readFileSync(src, 'utf8'));
const high = JSON.parse(readFileSync(`${root}src/styles/high-contrast.json`, 'utf8'));

const kebab = (s) => s.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
const px = (v) => (typeof v === 'number' ? `${v}px` : v);
const lines = [];
const add = (name, value) => lines.push(`  --${name}: ${value};`);
const group = (title) => lines.push('', `  /* ${title} */`);

// Only the design palette exists: the default Tailwind colours are removed so
// a stray `bg-blue-500` fails to compile instead of breaking the monochrome rule.
lines.push('  --color-*: initial;', '  --color-black: #000000;', '  --color-white: #ffffff;');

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
for (const [k, v] of Object.entries(t.type)) {
  const name = `text-${kebab(k)}`;
  add(name, px(v.size));
  if (v.lineHeight !== undefined) add(`${name}--line-height`, String(v.lineHeight));
  if (v.weight !== undefined) add(`${name}--font-weight`, String(v.weight));
  // A range such as "0.08em–0.14em" documents a spread; use its lower end.
  if (v.letterSpacing !== undefined) add(`${name}--letter-spacing`, String(v.letterSpacing).split('–')[0]);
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

if (process.argv.includes('--check')) {
  let cur = '';
  try {
    cur = readFileSync(out, 'utf8');
  } catch {
    /* missing */
  }
  if (cur !== css) {
    console.error('src/styles/tokens.css is out of date. Run `npm run tokens`.');
    process.exit(1);
  }
  console.log('tokens.css is up to date');
} else {
  writeFileSync(out, css);
  console.log(`wrote ${out}`);
}
