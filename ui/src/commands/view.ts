// Review and Edit view commands: layout, surround, tabs, the before view,
// and the Edit controls that have keys (clipping, rotate, flip).
import type { DetailTab, Surround } from '../domain/types';
import { useApp } from '../store/app';
import { halfPage } from '../store/scroll';
import { defineCommands } from './define';

const s = () => useApp.getState();

const ROTATIONS = ['0°', '90°', '180°', '270°'] as const;
const rotate = (quarterTurns: number) => {
  const cur = ROTATIONS.indexOf((s().ctl.rot as (typeof ROTATIONS)[number]) ?? '0°');
  s().setCtl('rot', ROTATIONS[(Math.max(0, cur) + quarterTurns + 4) % 4]);
};

export const viewCommands = defineCommands({
  'view.halfPageDown': { title: 'Scroll half a page down', run: () => halfPage(1) },
  'view.halfPageUp': { title: 'Scroll half a page up', run: () => halfPage(-1) },
  'view.toggleEdit': { title: 'Review ↔ edit frame', run: () => s().toggleEdit() },
  'review.cycleLayout': { title: 'Review layout: overview → strip → single', run: () => s().cycleReviewMode() },
  'view.cycleSurround': { title: 'Cycle surround', run: () => s().cycleSurround() },
  'view.setSurround': {
    title: 'Surround',
    run: (a: { which: 'review' | 'edit'; value: Surround }) => s().setSurround(a.which, a.value),
  },
  'view.before': {
    title: 'Hold: show before image',
    run: () => s().setBefore(true),
    release: () => s().setBefore(false),
  },
  'edit.tab': { title: 'Edit tab', run: (a: { tab: DetailTab }) => s().setDetailTab(a.tab) },
  'edit.toggleClipping': {
    title: 'Clipping warnings',
    run: () => s().setCtl('clip', s().ctl.clip === 'On' ? 'Off' : 'On'),
  },
  'edit.rotateLeft': { title: 'Rotate 90° left', run: () => rotate(-1) },
  'edit.rotateRight': { title: 'Rotate 90° right', run: () => rotate(1) },
  'edit.flip': {
    title: 'Flip horizontal',
    run: () => s().setCtl('flip', s().ctl.flip === 'Horizontal' ? 'Off' : 'Horizontal'),
  },
});
