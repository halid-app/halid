// Review and Edit view commands.
import type { Direction } from '../backend/contract.gen';
import type { DetailTab, ReviewMode, Surround } from '../domain/types';
import { keyLabel } from '../keys/describe';
import { useApp } from '../store/app';
import { halfPage } from '../store/scroll';
import { controlStops } from './controls';
import { defineCommands } from './define';
import { hasColour } from './mode';

const s = () => useApp.getState();

/** Round, as the keys turn and flip: 270° → 0°. */
const cycle = (control: 'rotate' | 'flip' | 'levels', direction: Direction) =>
  void s().control(control, { type: 'cycle', direction });

/** How far Alt+arrows pan, in pixels: a step, and with Shift. */
const PAN = { near: 120, far: 400 };

const sidebarControls = () => {
  const round = document.querySelector('[data-component="EditSidebar"] [data-ctl-panel]');
  return round ? controlStops(round) : [];
};

export const viewCommands = defineCommands({
  'view.halfPageDown': { title: 'Scroll half a page down', run: () => halfPage(1) },
  'view.halfPageUp': { title: 'Scroll half a page up', run: () => halfPage(-1) },
  'view.toggleEdit': { title: 'Review ↔ edit frame', run: () => s().toggleEdit() },
  'review.cycleLayout': { title: 'Review layout: overview → strip → single', run: () => s().cycleReviewMode() },
  'review.setLayout': { title: 'Review layout', run: (a: { layout: ReviewMode }) => s().setReviewMode(a.layout) },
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
  'edit.toggleFilmstrip': {
    title: 'Hide / show the filmstrip',
    keywords: ['strip', 'thumbnails', 'roll'],
    run: () => void s().toggleFilmstrip(),
  },
  // Edit's Tab is a console: from the image into the open tab's controls, Lab's steps too, and round them.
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
  'view.zoomIn': { title: 'Zoom in', run: () => s().zoomStep(true) },
  'view.zoomOut': { title: 'Zoom out', run: () => s().zoomStep(false) },
  'view.zoomFit': { title: 'Zoom to fit', run: () => s().setZoom('fit') },
  'view.zoom100': { title: 'Zoom 100%', run: () => s().setZoom(1) },
  'view.pan': {
    title: 'Pan when zoomed',
    run: (a: { dx: number; dy: number; coarse?: boolean }): void => {
      if (s().zoom === 'fit')
        return s().say(`Zoom in first — ${keyLabel('view.zoomIn')} or ${keyLabel('view.zoom100')}`);
      const by = a.coarse ? PAN.far : PAN.near;
      s().panBy(a.dx * by, a.dy * by);
    },
  },
  'edit.resetColour': { title: 'Reset colour', enabled: hasColour, run: () => s().resetColour() },
  'edit.rotateLeft': { title: 'Rotate 90° left', run: () => cycle('rotate', 'decrease') },
  'edit.rotateRight': { title: 'Rotate 90° right', run: () => cycle('rotate', 'increase') },
  'edit.flip': { title: 'Flip horizontal', run: () => cycle('flip', 'increase') },
  // Auto ↔ Locked at the levels in use (FR-LVL-03).
  'edit.lockLevels': { title: 'Lock the levels, or back to Auto', run: () => cycle('levels', 'increase') },
  // For a roll loaded the other way (FR-GEO-03): the frames flipped by hand keep how they look.
  'edit.flipScan': { title: 'Flip the whole scan', run: () => void s().flipScan() },
  // For a roll loaded upside down (FR-GEO-12): every frame turns, its own turns on top.
  'edit.turnScan': { title: 'Turn the whole scan 180°', run: () => void s().turnScan() },
});
