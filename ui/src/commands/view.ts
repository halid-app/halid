// Review and Edit view commands: layout, surround, tabs, the before view,
// the sidebar, Edit's zoom and pan, and the Edit settings that have keys
// (rotate, flip) and the clipping view.
import type { Direction } from '../backend/contract.gen';
import type { DetailTab, Surround } from '../domain/types';
import { keyLabel } from '../keys/describe';
import { useApp } from '../store/app';
import { halfPage } from '../store/scroll';
import { defineCommands } from './define';

const s = () => useApp.getState();

const nudge = (control: 'rotate' | 'flip', direction: Direction) =>
  void s().control(control, { type: 'nudge', direction, coarse: false });

const inEdit = () => s().screen === 'detail';

/** How far Alt+arrows pan, in pixels: a step, and with Shift. */
const PAN = { near: 120, far: 400 };

/** Alt+arrows' pans, for the shortcut sheet. */
export const PANS = (
  [
    [-1, 0],
    [1, 0],
    [0, -1],
    [0, 1],
  ] as const
).map(([dx, dy]) => ({ command: 'view.pan' as const, args: { dx, dy } }));

/** The sidebar's controls, for Tab from the image. */
const sidebarControls = () =>
  [...document.querySelectorAll<HTMLElement>('[data-component="EditSidebar"] [data-ctl]')].filter(
    (el) => el.tabIndex >= 0,
  );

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
  'edit.toggleSidebar': { title: 'Hide / show the sidebar', run: () => s().toggleSidebar() },
  // Tab from the image goes into the sidebar's controls, when the tab has any.
  'edit.focusControls': {
    title: 'Into the sidebar’s controls',
    enabled: () => !s().sidebar.hidden && sidebarControls().length > 0,
    run: () => sidebarControls()[0]?.focus(),
  },
  'edit.focusControlsLast': {
    title: 'Into the sidebar’s controls, from the end',
    enabled: () => !s().sidebar.hidden && sidebarControls().length > 0,
    run: () => sidebarControls().at(-1)?.focus(),
  },
  'edit.toggleClipping': { title: 'Clipping warnings', run: () => s().setClipping(!s().clipping) },
  'view.zoomIn': { title: 'Zoom in', enabled: inEdit, run: () => s().zoomStep(true) },
  'view.zoomOut': { title: 'Zoom out', enabled: inEdit, run: () => s().zoomStep(false) },
  'view.zoomFit': { title: 'Zoom to fit', enabled: inEdit, run: () => s().setZoom('fit') },
  'view.zoom100': { title: 'Zoom 100%', enabled: inEdit, run: () => s().setZoom(1) },
  'view.pan': {
    title: 'Pan when zoomed',
    enabled: inEdit,
    run: (a: { dx: number; dy: number; far?: boolean }): void => {
      if (s().zoom === 'fit')
        return s().toast(`Zoom in first — ${keyLabel('view.zoomIn')} or ${keyLabel('view.zoom100')}`);
      const by = a.far ? PAN.far : PAN.near;
      s().panBy(a.dx * by, a.dy * by);
    },
  },
  'edit.resetColour': { title: 'Reset colour', run: () => s().resetColour() },
  'edit.rotateLeft': { title: 'Rotate 90° left', run: () => nudge('rotate', 'decrease') },
  'edit.rotateRight': { title: 'Rotate 90° right', run: () => nudge('rotate', 'increase') },
  'edit.flip': { title: 'Flip horizontal', run: () => nudge('flip', 'increase') },
});
