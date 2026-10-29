// macOS signing for ui/scripts/build-app.mjs (NFR-DIST-01, #182): the
// self-signed identity of ui/scripts/signing-identity.sh, the same for every
// release, so macOS keeps what it allowed the app across updates, and
// install.sh's pinned requirement holds.
//
// - HALID_SIGNING_DIR: where the identity is (~/.halid-signing by default;
//   the release workflow imports the secrets into one of its own).
// - HALID_SIGN=required: no identity is an error (the release workflow);
//   HALID_SIGN=adhoc: signed ad hoc, as without one.
//
// Tauri signs with it by its certificate's hash (APPLE_SIGNING_IDENTITY).
// codesign finds it only while its keychain is on the search list, so the
// keychain is added for the build and the list is put back as it was, also
// when the build fails or is stopped.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const script = fileURLToPath(new URL('signing-identity.sh', import.meta.url));

/** The identity to sign with: its keychain, its password and its certificate's hash; null to sign ad hoc. */
export function signingIdentity(env = process.env) {
  const mode = env.HALID_SIGN ?? 'auto';
  if (mode === 'adhoc') return null;
  const dir = env.HALID_SIGNING_DIR || join(homedir(), '.halid-signing');
  const keychain = join(dir, 'halid-signing.keychain-db');
  const password = join(dir, 'keychain.password');
  if (!existsSync(keychain) || !existsSync(password)) {
    if (mode === 'required') throw new Error(`HALID_SIGN=required, but there's no signing identity in ${dir}`);
    console.warn(`No signing identity in ${dir}: signing ad hoc (\`npm run signing:identity\` makes one).`);
    return null;
  }
  const hash = execFileSync('bash', [script, '--print'], { env: { ...env, HALID_SIGNING_DIR: dir } })
    .toString()
    .trim();
  return { keychain, password: readFileSync(password, 'utf8').trim(), hash };
}

const searchList = () =>
  execFileSync('security', ['list-keychains', '-d', 'user'])
    .toString()
    .split('\n')
    .map((l) => l.trim().replace(/^"|"$/g, ''))
    .filter(Boolean);

/** Run `build` with the identity's keychain on the search list, and Tauri told to sign with it. */
export async function withIdentity(identity, build) {
  execFileSync('security', ['unlock-keychain', '-p', identity.password, identity.keychain]);
  const list = searchList();
  let restored = false;
  const restore = () => {
    if (restored) return;
    restored = true;
    execFileSync('security', ['list-keychains', '-d', 'user', '-s', ...list]);
  };
  const stop = () => {
    restore();
    process.exit(130);
  };
  process.on('exit', restore);
  process.on('SIGINT', stop);
  process.on('SIGTERM', stop);
  execFileSync('security', ['list-keychains', '-d', 'user', '-s', ...list, identity.keychain]);
  process.env.APPLE_SIGNING_IDENTITY = identity.hash;
  try {
    await build();
  } finally {
    restore();
    process.off('SIGINT', stop);
    process.off('SIGTERM', stop);
  }
}

/** The requirement install.sh pins, or null while none is (the identity isn't made yet). */
function pinnedRequirement() {
  const pin = /^REQUIREMENT='(.*)'$/m.exec(readFileSync(root('install.sh'), 'utf8'))?.[1];
  return pin || null;
}

/**
 * A built app signed with the identity: its signature checks, and it meets
 * the requirement install.sh pins, so install.sh and macOS take it as Halid.
 */
export function checkSigned(app, identity) {
  execFileSync('codesign', ['--verify', '--deep', '--strict', app], { stdio: 'inherit' });
  const pin = pinnedRequirement();
  const made = `identifier "io.github.halid-app.halid" and certificate root = H"${identity.hash}"`;
  if (pin && pin.toLowerCase() !== made.toLowerCase())
    throw new Error(`${app} is signed with certificate ${identity.hash}, not the one install.sh pins:\n  ${pin}`);
  execFileSync('codesign', ['--verify', '--deep', '--strict', `-R=${pin ?? made}`, app], { stdio: 'inherit' });
  console.log(`Signed with "Halid Signing" (${identity.hash})${pin ? ', as install.sh pins' : ''}.`);
}
