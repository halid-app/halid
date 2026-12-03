import js from '@eslint/js';
import globals from 'globals';
import tseslint from 'typescript-eslint';
import reactHooks from 'eslint-plugin-react-hooks';
import jsxA11y from 'eslint-plugin-jsx-a11y';

export default tseslint.config(
  { ignores: ['dist', '.shots', 'node_modules'] },
  {
    files: ['**/*.{ts,tsx}'],
    extends: [js.configs.recommended, ...tseslint.configs.recommended, jsxA11y.flatConfigs.recommended],
    languageOptions: { ecmaVersion: 2023, globals: globals.browser },
    plugins: { 'react-hooks': reactHooks },
    rules: {
      ...reactHooks.configs.recommended.rules,
      // The app is keyboard-first: interactive <div>s get their keys from the
      // global dispatcher (src/keys), not per-element handlers.
      'jsx-a11y/click-events-have-key-events': 'off',
      'jsx-a11y/no-static-element-interactions': 'off',
      'jsx-a11y/no-noninteractive-element-interactions': 'off',
      // A dialog's text or page that scrolls takes focus and is a Tab stop, so Tab can go round from it: a named region.
      'jsx-a11y/no-noninteractive-tabindex': ['error', { tags: [], roles: ['tabpanel', 'region'] }],
    },
  },
  // The mock data (src/mock) is the mock backend's: the UI sees only the backend interface.
  {
    files: ['src/**/*.{ts,tsx}'],
    ignores: ['src/backend/mock/**', 'src/mock/**'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          patterns: [
            {
              group: ['**/mock/*', './mock/*', '!**/backend/mock/*'],
              message: 'Only src/backend/mock uses the mock data in src/mock.',
            },
          ],
        },
      ],
    },
  },
  // Keyboard first: the dispatcher in src/keys owns the keys, through the key map. And sizes come from the
  // design's scales (src/styles/design-tokens.json, and Tailwind's spacing): a size in px written into a class
  // always compiles, where a colour outside the palette doesn't. One block, as a file keeps only the last
  // `no-restricted-syntax` it matches.
  {
    files: ['src/**/*.{ts,tsx}'],
    ignores: ['src/keys/**', 'src/**/*.test.{ts,tsx}'],
    rules: {
      'no-restricted-syntax': [
        'error',
        {
          selector: 'JSXAttribute[name.name=/^onKey(Down|Up|Press)(Capture)?$/]',
          message: 'No element takes a key handler: bind a command in src/keys/keymap.ts.',
        },
        {
          selector: "CallExpression[callee.property.name='addEventListener'][arguments.0.value=/^key(down|up|press)$/]",
          message: 'Key events are the dispatcher’s (src/keys): bind a command in src/keys/keymap.ts.',
        },
        ...[
          ['Literal', 'value'],
          ['TemplateElement', 'value.raw'],
        ].flatMap(([node, field]) => [
          {
            // Anywhere in an arbitrary value: `text-[13px]`, `grid-cols-[96px_minmax(0,1fr)]`, `max-w-[calc(100%-32px)]`.
            selector: `${node}[${field}=/-\\[[^\\]]*\\dpx/]`,
            message:
              'A size in px: use the design’s type scale or a size token (design-tokens.json), or the spacing scale (`--spacing(24)`).',
          },
          {
            selector: `${node}[${field}=/shadow-\\[[^\\]]*rgba/]`,
            message: 'A shadow written out: use one of the design’s (design-tokens.json `shadow`).',
          },
        ]),
      ],
    },
  },
  // The design system (src/ui) is plain: what it shows comes in as props.
  {
    files: ['src/ui/**/*.{ts,tsx}'],
    ignores: ['src/ui/**/*.test.tsx'],
    rules: {
      '@typescript-eslint/no-restricted-imports': [
        'error',
        {
          patterns: [
            {
              group: [
                '../store',
                '../store/*',
                '../commands',
                '../commands/*',
                '../backend',
                '../backend/*',
                '../keys',
                '../keys/*',
              ],
              allowTypeImports: true,
              message: 'src/ui is plain: it takes state and actions as props (types are fine).',
            },
            {
              group: ['../features/*', '../pages/*', '../App'],
              message: 'src/ui sits under the features and pages, never on them.',
            },
          ],
        },
      ],
    },
  },
  { files: ['scripts/**/*.mjs'], languageOptions: { globals: globals.node } },
);
