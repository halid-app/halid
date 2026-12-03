// `just install` on Windows and Linux: the build `just app` made, installed as a release installs (macOS: install.sh --from).
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const EXE = 'halid-app';
const root = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const { version } = JSON.parse(readFileSync(root('ui/package.json'), 'utf8'));

function die(why) {
  console.error(`Halid wasn't installed: ${why}`);
  process.exit(1);
}

/** This version's bundle of one kind, `Halid_<version>_<arch><ending>`: an older build may lie beside it. */
function bundle(kind, ending) {
  const dir = root(`target/release/bundle/${kind}`);
  const found = existsSync(dir)
    ? readdirSync(dir).filter((f) => f.startsWith(`Halid_${version}_`) && f.endsWith(ending))
    : [];
  if (found.length !== 1) die(`expected one Halid ${version} ${kind} bundle in ${dir}, found ${found.length}.`);
  return join(dir, found[0]);
}

const running = () =>
  process.platform === 'win32'
    ? execFileSync('tasklist', ['/FI', `IMAGENAME eq ${EXE}.exe`, '/NH'], { encoding: 'utf8' }).includes(`${EXE}.exe`)
    : spawnSync('pgrep', ['-x', EXE]).status === 0;

if (process.platform === 'win32') {
  const setup = bundle('nsis', '-setup.exe');
  // The installer would end a running Halid unasked: without /F, taskkill asks it to close, as its window's ✕ does, so it saves first and an export under way makes it ask.
  if (running()) {
    console.log('Quitting Halid…');
    spawnSync('taskkill', ['/IM', `${EXE}.exe`], { stdio: 'ignore' });
    for (let i = 0; i < 60 && running(); i++) await sleep(500);
    if (running()) die('Halid is still open. Quit it (an export may be running), then run this again.');
  }
  // Passive: a progress bar and no questions; /R opens Halid when it's done.
  const { status } = spawnSync(setup, ['/P', '/R'], { stdio: 'inherit' });
  if (status !== 0) die(`the installer stopped (exit ${status}).`);
  console.log('Halid is installed.');
} else if (process.platform === 'linux') {
  const image = bundle('appimage', '.AppImage');
  const dir = process.env.HALID_INSTALL_DIR || join(homedir(), 'Applications');
  const dest = join(dir, 'Halid.AppImage');
  mkdirSync(dir, { recursive: true });
  // Swapped in by a rename, so a Halid that's open keeps running the file it started from.
  copyFileSync(image, `${dest}.part`);
  chmodSync(`${dest}.part`, 0o755);
  renameSync(`${dest}.part`, dest);
  if (running()) {
    console.log(`Halid is installed in ${dest}. It's open: the new version starts when you next open it.`);
  } else {
    spawn(dest, [], { detached: true, stdio: 'ignore' })
      .on('error', (e) => console.error(`Halid is installed, but didn't open: ${e.message}`))
      .unref();
    console.log(`Halid is installed in ${dest}, and opening.`);
  }
} else {
  die('on macOS, `just install` runs install.sh.');
}
