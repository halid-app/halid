// Export (§6.9), a slice of the app store: the dialog with the core's
// plan (FR-LAB-12), the file name field (FR-EXP-04), the queue (FR-EXP-05),
// a finished export's toast, and quitting while an export runs.
import { backend } from '../backend';
import type {
  Control,
  ExportPlan,
  FrameId,
  JobView,
  NamePreview,
  Op,
  Pick as VariantRef,
} from '../backend/contract.gen';
import { cancelledToast, canReveal, isActive, startedToast } from '../domain/exportJobs';
import { completion, insertToken } from '../domain/template';
import { keyLabel } from '../keys/describe';
import { clampIndex } from '../lib/lists';
import type { useApp } from './app';
import { useData } from './data';
import { focusControl } from './dom';
import type { FailureState } from './failure';
import { OFFLINE } from './messages';
import type { Overlay, OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface ExportState {
  /** What the export dialog shows: the core's plan (FR-LAB-12). */
  exportPlan: ExportPlan | null;
  /** The export dialog's settings are open (Settings ▸, `S`). */
  exportSettingsOpen: boolean;
  /** The export queue's chosen job, by its place in the list. */
  queueSel: number;
  /** A finished export's toast (ExportToast): the job as it ended. */
  exportToast: JobView | null;
  /** The Export tab's preview of the frame on show: its file name, and where it goes. */
  namePreview: NamePreview | null;
  /**
   * The file name field being typed in (TemplateField): its text and
   * caret, the token list's choice, and whether Esc closed the list.
   */
  templateEdit: { text: string; caret: number; hi: number; closed: boolean };
}

/** The file name field as typed, its token list on its first token and not closed. */
const freshTemplateEdit = (text: string, caret: number): ExportState['templateEdit'] => ({
  text,
  caret,
  hi: 0,
  closed: false,
});

export const initialExport = (): ExportState => ({
  exportPlan: null,
  exportSettingsOpen: false,
  queueSel: 0,
  exportToast: null,
  namePreview: null,
  templateEdit: freshTemplateEdit('', 0),
});

export interface ExportActions {
  /**
   * The export dialog for the whole roll, or the frame on show
   * (`Ctrl+Shift+E`); `settings`, with its settings open (the palette's
   * "Export settings…").
   */
  openExport(scope?: 'roll' | 'frame', settings?: boolean): Promise<void>;
  doExport(all: boolean): void;
  /** The name the template gives the frame on show, and where it would go (the Export tab). */
  refreshNamePreview(): Promise<void>;
  /** The file name field gets focus: typing starts from the template as set. */
  beginTemplateEdit(text: string, caret: number): void;
  /** The file name field's text and caret, as typed: the template is set to it. */
  editTemplate(text: string, caret: number): void;
  /** The field's caret moved: the token list follows it. */
  moveTemplateCaret(caret: number): void;
  tokenMove(delta: number): void;
  /** A token into the template at the caret: `name` (a chip), or the token list's choice. */
  insertTemplateToken(name?: string): void;
  closeTokenList(): void;
  /** "Choose…": a folder to export into (FR-EXP-10), through the system's picker. */
  chooseExportFolder(): Promise<void>;
  /** The dialog's plan again: its settings or scope changed. */
  replanExport(): Promise<void>;
  /** `F`: the whole roll ↔ the frame on show. */
  switchExportScope(): void;
  toggleExportSettings(): void;
  /** What a blocked export's button does: fix the file name, or choose a folder. */
  exportBlockAction(): Promise<void>;
  /** The export queue (`Ctrl J`), open or closed. */
  toggleQueue(): void;
  queueMove(delta: number): void;
  /** Cancel a job, the queue's chosen one or `job`: the frames written stay. */
  cancelJob(job?: number): Promise<void>;
  /** Show a job's folder in the file manager: the chosen one's, or `job`'s. */
  revealJob(job?: number): Promise<void>;
  clearJobs(): Promise<void>;
  showExportToast(job: JobView): void;
  /** Quit: while an export runs, ask first (QuitWhileExporting). */
  askQuit(): void;
  /** Cancel every export, then quit. */
  confirmQuit(): Promise<void>;
}

export interface ExportHost
  extends
    SliceHost<ExportState & FailureState & { overlay: Overlay }, Partial<ExportState>>,
    OverlayHost<'export' | 'queue' | 'quit', Partial<ExportState>> {
  /**
   * What the dialog exports: the open variant in Review and Edit, else the
   * roll on show's pick. On the library, its selected roll is on show then.
   */
  subject(): VariantRef | null;
  /** Whether Review or Edit is on show. */
  onScan(): boolean;
  /** The active frame of the open scan. */
  frame(): FrameId | undefined;
  /** The selected frames of the open scan, the active one alone without a selection (FR-ROLL-03). */
  selected(): FrameId[];
}

/** How long a finished export's toast stays. */
const EXPORT_TOAST_MS = 9000;
let toastTimer: ReturnType<typeof setTimeout> | undefined;

/** The finished export's toast, gone: a new session's. */
export const stopExportToast = () => clearTimeout(toastTimer);

/** Whether any export is running or waiting. */
const exporting = (jobs: readonly JobView[]) => jobs.some(isActive);

const data = () => useData.getState();

export function watchExport(app: typeof useApp) {
  // A job that has just finished says so (ExportToast); a cancelled one,
  // in a plain toast.
  useData.subscribe((d, prev) => {
    if (d.exports === prev.exports) return;
    const before = new Map(prev.exports.map((j) => [j.job, j.state.type]));
    for (const job of d.exports) {
      const was = before.get(job.job);
      if (was !== 'running' && was !== 'waiting') continue;
      if (job.state.type === 'done') app.getState().showExportToast(job);
      else if (job.state.type === 'cancelled') app.getState().toast(cancelledToast(job));
    }
  });
  // The export dialog follows the settings: changed in it, or anywhere else.
  useData.subscribe((d, prev) => {
    if (d.preferenceValues !== prev.preferenceValues && app.getState().overlay === 'export')
      void app.getState().replanExport();
  });
}

export function exportActions(host: ExportHost): ExportActions {
  const cancelAndQuit = async () => {
    // An engine that stopped can't cancel them: quit all the same.
    await host.send({ type: 'cancelAll' }).catch(() => null);
    await backend().platform.quit();
  };
  const setPreference = (control: Control, op: Op) => host.send({ type: 'setPreference', control, op });
  const job = (id: number | undefined) =>
    id === undefined ? data().exports[host.state().queueSel] : data().exports.find((j) => j.job === id);

  const openExport = async (scope: 'roll' | 'frame' = 'roll', settings = false) => {
    const subject = host.subject();
    if (!subject) return;
    const frame = host.frame();
    const selected = host.selected();
    // "This frame" is the selection when there's one (FR-EXP-03).
    const planScope =
      scope !== 'frame' || !host.onScan() || !frame
        ? { type: 'roll' as const }
        : selected.length > 1
          ? { type: 'frames' as const, frames: selected }
          : { type: 'frame' as const, frame };
    // The core plans it (FR-LAB-12): an offline roll gets no dialog.
    const reply = await host.send({ type: 'planExport', ...subject, scope: planScope }, { offline: OFFLINE.export });
    if (reply?.type !== 'exportPlan') return;
    if (reply.plan.blocked?.type === 'offline') {
      host.toast(OFFLINE.export);
      return;
    }
    host.open('export', {
      exportPlan: reply.plan,
      exportSettingsOpen: settings || host.state().exportSettingsOpen,
    });
  };

  const refreshNamePreview = async () => {
    const frame = host.frame();
    if (!frame) return;
    const reply = await host.send({ type: 'namePreview', frame }, { noOpenScan: null, notFound: null });
    if (reply?.type === 'namePreview') host.set({ namePreview: reply.preview });
  };

  const editTemplate = (text: string, caret: number) => {
    host.set({ templateEdit: freshTemplateEdit(text, caret) });
    void setPreference('exportTemplate', { type: 'set', value: text });
  };

  const chooseExportFolder = async () => {
    const folder = await backend().platform.chooseExportFolder();
    if (!folder) return;
    await setPreference('exportFolder', { type: 'set', value: folder });
    await setPreference('exportDestination', { type: 'set', value: 'folder' });
    void refreshNamePreview();
  };

  const exportBlockAction = async () => {
    const block = host.state().exportPlan?.blocked;
    if (!block) return;
    if (block.type === 'template') {
      host.set({ exportSettingsOpen: true });
      // Once it's drawn.
      setTimeout(() => focusControl('exportTemplate'), 0);
    } else if (block.type === 'noFolder' || block.type === 'notWritable') {
      // The plan follows the preference.
      await chooseExportFolder();
    }
  };

  return {
    openExport,
    async replanExport() {
      const plan = host.state().exportPlan;
      if (!plan || host.state().overlay !== 'export') return;
      const reply = await host.send(
        { type: 'planExport', scan: plan.scan, variant: plan.variant, scope: plan.scope },
        { offline: OFFLINE.export },
      );
      if (reply?.type === 'exportPlan' && host.state().overlay === 'export') host.set({ exportPlan: reply.plan });
    },
    switchExportScope() {
      const plan = host.state().exportPlan;
      if (!plan || !host.onScan()) return;
      void openExport(plan.scope.type === 'roll' ? 'frame' : 'roll');
    },
    toggleExportSettings() {
      host.set({ exportSettingsOpen: !host.state().exportSettingsOpen });
    },
    exportBlockAction,
    toggleQueue() {
      // Open, it says what the finished export's toast said.
      if (host.state().overlay === 'queue') host.close();
      else host.open('queue', { queueSel: 0, exportToast: null });
    },
    queueMove(delta) {
      const n = data().exports.length;
      if (n) host.set({ queueSel: clampIndex(host.state().queueSel + delta, n) });
    },
    async cancelJob(id) {
      const j = job(id);
      if (j && isActive(j)) await host.send({ type: 'cancelJob', job: j.job });
    },
    async revealJob(id) {
      const j = job(id);
      if (j && canReveal(j)) await backend().platform.reveal(j.title.destination);
    },
    async clearJobs() {
      await host.send({ type: 'clearJobs' });
      host.set({ queueSel: 0 });
    },
    showExportToast(j) {
      clearTimeout(toastTimer);
      host.set({ exportToast: j });
      toastTimer = setTimeout(() => host.set({ exportToast: null }), EXPORT_TOAST_MS);
    },
    askQuit() {
      if (!exporting(data().exports)) void backend().platform.quit();
      // The failure page has no room to ask: Quit there stops the exports.
      else if (host.state().failure) void cancelAndQuit();
      else host.open('quit');
    },
    confirmQuit: cancelAndQuit,
    async doExport(all) {
      const plan = host.state().exportPlan;
      if (!plan) return;
      // Blocked, ↵ and A do what its button says (ExportBlocked).
      if (plan.blocked) return exportBlockAction();
      const offer = all ? plan.offers.find((o) => o.offer.type === 'all') : plan.offers[0];
      // A scan without frames offers nothing.
      if (!offer) return;
      host.close();
      const busy = exporting(data().exports);
      // The core queues it (FR-EXP-05); the queue's progress comes as `exports` events.
      const reply = await host.send({ type: 'export', scan: plan.scan, variant: plan.variant, offer: offer.offer });
      if (reply?.type === 'exportStarted')
        host.toast(startedToast(offer.count, plan.destination ?? '', busy, keyLabel('queue.toggle')));
    },
    refreshNamePreview,
    beginTemplateEdit(text, caret) {
      host.set({ templateEdit: freshTemplateEdit(text, caret) });
    },
    editTemplate,
    moveTemplateCaret(caret) {
      const e = host.state().templateEdit;
      if (e.caret !== caret) host.set({ templateEdit: { ...e, caret, hi: 0 } });
    },
    tokenMove(delta) {
      const e = host.state().templateEdit;
      const n = completion(e.text, e.caret, data().catalog.tokens)?.matches.length ?? 0;
      if (n) host.set({ templateEdit: { ...e, hi: (e.hi + delta + n) % n } });
    },
    insertTemplateToken(name) {
      const e = host.state().templateEdit;
      const chosen = name ?? completion(e.text, e.caret, data().catalog.tokens)?.matches[e.hi]?.name;
      if (!chosen) return;
      const r = insertToken(e.text, e.caret, chosen);
      editTemplate(r.text, r.caret);
    },
    closeTokenList() {
      host.set({ templateEdit: { ...host.state().templateEdit, closed: true } });
    },
    chooseExportFolder,
  };
}
