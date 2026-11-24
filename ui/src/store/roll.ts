// The roll page (§6.11, §6.12), a slice of the app store: its metadata, its
// scans and variants as rows, the selected variant's own settings
// (FR-LIB-13), renaming in place, the pick, removing a scan or the roll,
// which never deletes files, starting a damaged scan over, and bringing back
// a scan's earlier settings.
import { backend } from '../backend';
import { ASIDE_DAMAGED } from '../backend/contract.gen';
import type {
  Control,
  EarlierSettings,
  Format,
  Op,
  Pick as VariantRef,
  RollEntry,
  RollId,
  RollPatch,
  ScanId,
  VariantView,
} from '../backend/contract.gen';
import { rowOf, sameVariant, scansOf, variantOf } from '../domain/rolls';
import { keyLabel } from '../keys/describe';
import { clampIndex } from '../lib/lists';
import { useData } from './data';
import { IDS, selectField } from './dom';
import type { Messages } from './messages';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface RollState {
  /** The roll page's selected scan and variant. */
  rowSel: VariantRef | null;
  /** The selected variant's own settings: the roll page's Conversion section (FR-LIB-13). */
  rollVariant: VariantView | null;
  /** A variant being renamed on the roll page, and the name so far. */
  renaming: (VariantRef & { text: string }) | null;
  /** The roll page's Single day / Range switch, until the dates say. */
  shotMode: 'single' | 'range' | null;
  formFocus: boolean;
  /** The damaged scan "Start over" asks about. */
  startingOver: ScanId | null;
  /** A scan's earlier settings "Bring back" asks about (FR-DATA-08). */
  bringingBack: { scan: ScanId; earlier: EarlierSettings } | null;
  /** Where the roll's pick moves if the variant or scan being asked about goes, as the core says (FR-VER-03). */
  pickAfter: VariantRef | null;
}

export const initialRoll = (): RollState => ({
  rowSel: null,
  rollVariant: null,
  renaming: null,
  shotMode: null,
  formFocus: false,
  startingOver: null,
  bringingBack: null,
  pickAfter: null,
});

/** Shot on a single day: no end date, unless the roll page switched to Range. */
export const isSingleDay = (s: Pick<RollState, 'shotMode'>, r: RollEntry | undefined) =>
  s.shotMode ? s.shotMode === 'single' : !r?.shot.end;

export interface RollActions {
  setRoll(id: RollId, patch: RollPatch, messages?: Messages): void;
  setFormat(format: Format): void;
  setShotMode(mode: 'single' | 'range'): void;
  setRowSel(ref: VariantRef): void;
  moveRow(delta: number): void;
  setPick(): Promise<void>;
  newVariant(from: 'duplicate' | 'auto'): Promise<void>;
  /** Delete the selected variant (⌫): asks first, saying where the pick moves. */
  askDelVar(): Promise<void>;
  delVar(): Promise<void>;
  /** The selected variant's settings, read again: when the selection changes. */
  loadRollVariant(): Promise<void>;
  /** One of the selected variant's own settings, changed from the roll page. */
  rollControl(control: Control, op: Op): Promise<void>;
  /** The selected variant's recipe, by name, or none (FR-ADJ-06). */
  rollRecipe(recipe: string | null): Promise<void>;
  /** Rename the selected variant in place (R, F2). */
  startRename(): void;
  setRenameText(text: string): void;
  commitRename(): Promise<void>;
  cancelRename(): void;
  /** Remove the selected scan from the library (⇧⌫): asks first, saying where the pick moves. */
  askRemoveScan(): Promise<void>;
  removeScan(): Promise<void>;
  /** Start over a scan whose settings are damaged with no good copy: asks first. */
  askStartOver(scan: ScanId): void;
  startOver(): Promise<void>;
  /**
   * Bring back a scan's earlier settings, set aside by start over
   * (FR-DATA-08): asks first. Without `name`, the newest that can come back.
   */
  askBringBack(scan: ScanId, name?: string): Promise<void>;
  bringBack(): Promise<void>;
  /** Show a scan's settings that can't be read in the file manager. */
  revealSettings(scan: ScanId): Promise<void>;
  openSelVariant(): void;
  removeCur(): Promise<void>;
  setFormFocus(on: boolean): void;
}

export interface RollHost
  extends
    SliceHost<RollState & { rollId: RollId | null }, Partial<RollState>>,
    OverlayHost<
      'delVar' | 'removeScan' | 'remove' | 'startOver' | 'bringBack',
      Partial<RollState> & { screen?: 'library' }
    > {
  /** The roll on show. */
  roll(): RollEntry | undefined;
  openVariant(roll: RollId, ref: VariantRef): Promise<void>;
  /** A roll's page, with `row` selected. */
  openRoll(roll: RollId, row: VariantRef): void;
}

const data = () => useData.getState();

export function rollActions(host: RollHost): RollActions {
  const rollScans = () => {
    const r = host.roll();
    return r ? scansOf(r, data().setups, data().flats) : [];
  };

  const setRoll = (id: RollId, patch: RollPatch, messages?: Messages) => {
    void host.send({ type: 'updateRollMeta', roll: id, patch }, messages);
  };

  return {
    setRoll,
    setFormat(format) {
      const r = host.roll();
      if (!r) return;
      if (JSON.stringify(format) !== JSON.stringify(r.format))
        host.toast('Format changes the strip length — frames are re-cut');
      setRoll(r.id, { format });
    },
    setShotMode(mode) {
      const r = host.roll();
      host.set({ shotMode: mode });
      if (r && mode === 'single' && r.shot.end) setRoll(r.id, { shot: { start: r.shot.start } });
    },
    setRowSel(rowSel) {
      host.set({ rowSel });
    },
    moveRow(delta) {
      const rows = rollScans().flatMap((sc) => sc.variants.map((v) => ({ scan: sc.id, variant: v.id })));
      const i = rows.findIndex((x) => sameVariant(x, host.state().rowSel));
      const next = rows[clampIndex(i + delta, rows.length)];
      if (next) host.set({ rowSel: next });
    },
    async setPick() {
      const r = host.roll();
      const sel = host.state().rowSel;
      if (!r || !sel || sameVariant(sel, r.pick)) return;
      const { scan, variant } = variantOf(rollScans(), sel);
      if (await host.send({ type: 'setPick', roll: r.id, pick: sel }))
        host.toast(`${scan?.name} · ${variant?.name} is now the pick`);
    },
    async newVariant(from) {
      const sel = host.state().rowSel;
      if (!sel) return;
      const reply = await host.send({
        type: 'createVariant',
        scan: sel.scan,
        from: from === 'duplicate' ? { type: 'duplicate', variant: sel.variant } : { type: 'auto' },
        name: null,
      });
      if (reply?.type !== 'variantCreated') return;
      const source = variantOf(rollScans(), sel).variant;
      const ref = { scan: sel.scan, variant: reply.variant };
      host.set({ rowSel: ref });
      const { scan, variant } = variantOf(rollScans(), ref);
      host.toast(
        from === 'duplicate'
          ? `Duplicated “${source?.name}” as “${variant?.name}”`
          : `Added “${variant?.name}” to ${scan?.name}`,
      );
    },
    async askDelVar() {
      const { scan, variant } = variantOf(rollScans(), host.state().rowSel);
      if (!scan || !variant) return;
      const reply = await host.send(
        { type: 'deleteVariant', scan: scan.id, variant: variant.id, apply: false },
        { lastVariant: `${scan.name} has one variant — a scan needs at least one` },
      );
      if (reply?.type === 'removal') host.open('delVar', { pickAfter: reply.pick });
    },
    async delVar() {
      const sel = host.state().rowSel;
      const { scan, variant } = variantOf(rollScans(), sel);
      if (!sel || !scan || !variant) return;
      const at = scan.variants.findIndex((v) => v.id === variant.id);
      if (!(await host.send({ type: 'deleteVariant', scan: scan.id, variant: variant.id, apply: true }))) return;
      const left = rollScans().find((x) => x.id === scan.id)?.variants ?? [];
      const next = left[Math.max(0, at - 1)];
      host.close({ rowSel: next ? { scan: scan.id, variant: next.id } : null });
      host.toast(`Deleted “${variant.name}” · ${keyLabel('library.undo')} to undo`);
    },
    openSelVariant() {
      const { rollId, rowSel } = host.state();
      if (rollId && rowSel) void host.openVariant(rollId, rowSel);
    },
    async loadRollVariant() {
      const sel = host.state().rowSel;
      // An offline scan has nothing to show.
      const reply = sel
        ? await host.send({ type: 'getVariant', ...sel }, { offline: null, notLoaded: null, notFound: null })
        : null;
      if (sameVariant(host.state().rowSel, sel))
        host.set({ rollVariant: reply?.type === 'variant' ? reply.variant : null });
    },
    async rollControl(control, op) {
      const sel = host.state().rowSel;
      if (!sel) return;
      const reply = await host.send({ type: 'variantControl', ...sel, control, op });
      if (reply?.type === 'variant' && sameVariant(host.state().rowSel, sel)) host.set({ rollVariant: reply.variant });
    },
    async rollRecipe(recipe) {
      const sel = host.state().rowSel;
      if (!sel) return;
      const reply = await host.send({ type: 'setVariantRecipe', ...sel, recipe });
      if (reply?.type === 'variant' && sameVariant(host.state().rowSel, sel)) host.set({ rollVariant: reply.variant });
    },
    startRename() {
      const sel = host.state().rowSel;
      const { variant } = variantOf(rollScans(), sel);
      if (!sel || !variant) return;
      host.set({ renaming: { ...sel, text: variant.name } });
      selectField(IDS.renameInput);
    },
    setRenameText(text) {
      const r = host.state().renaming;
      if (r) host.set({ renaming: { ...r, text } });
    },
    async commitRename() {
      const r = host.state().renaming;
      if (!r) return;
      host.set({ renaming: null });
      const old = variantOf(rollScans(), r).variant?.name;
      const name = r.text.trim();
      // An empty or unchanged name changes nothing.
      if (!name || name === old) return;
      if (await host.send({ type: 'renameVariant', scan: r.scan, variant: r.variant, name }))
        host.toast(`Renamed “${old}” to “${name}”`);
    },
    cancelRename() {
      host.set({ renaming: null });
    },
    async askRemoveScan() {
      const r = host.roll();
      const scan = host.state().rowSel?.scan;
      if (!r || !scan) return;
      // A roll's only scan: removing it removes the roll, which asks as such.
      if (r.scans.length < 2) return host.open('remove');
      const reply = await host.send({ type: 'removeFromLibrary', target: { type: 'scan', scan }, apply: false });
      if (reply?.type === 'removal') host.open('removeScan', { pickAfter: reply.pick });
    },
    async removeScan() {
      const scans = rollScans();
      const at = scans.findIndex((x) => x.id === host.state().rowSel?.scan);
      const scan = scans[at];
      if (!scan) return;
      if (!(await host.send({ type: 'removeFromLibrary', target: { type: 'scan', scan: scan.id }, apply: true })))
        return;
      const left = rollScans();
      const next = left[Math.min(at, left.length - 1)];
      host.close({ rowSel: next?.variants[0] ? { scan: next.id, variant: next.variants[0].id } : null });
      host.toast(`Removed ${scan.name} from the library — its files are untouched`);
    },
    askStartOver(scan) {
      if (data().unreadable[scan]?.type !== 'damaged') return;
      host.open('startOver', { startingOver: scan });
    },
    async startOver() {
      const scan = host.state().startingOver;
      const name = rollScans().find((x) => x.id === scan)?.name;
      if (!scan || !(await host.send({ type: 'startOver', scan }))) return;
      host.close();
      host.toast(
        `Started ${name ?? 'the scan'} over — its old settings are kept beside the RAW files, in .halid.${ASIDE_DAMAGED}`,
      );
    },
    async askBringBack(scan, name) {
      const reply = await host.send({ type: 'earlierSettings', scan });
      if (reply?.type !== 'earlierSettings') return;
      const earlier = reply.earlier.find((e) => e.settings.type === 'saved' && (!name || e.name === name));
      if (!earlier) {
        host.toast('This scan has no earlier settings to bring back');
        return;
      }
      host.open('bringBack', { bringingBack: { scan, earlier } });
    },
    async bringBack() {
      const asked = host.state().bringingBack;
      if (!asked) return;
      const reply = await host.send({ type: 'bringBack', scan: asked.scan, name: asked.earlier.name });
      if (reply?.type !== 'broughtBack') return;
      host.close();
      host.openRoll(reply.roll, rowOf(data().rolls, reply.roll, reply.scan));
      host.toast(
        reply.setAside
          ? `The earlier settings are back — the ones before are kept beside the RAW files, in .halid.${reply.setAside}`
          : 'The earlier settings are back',
      );
    },
    async revealSettings(scan) {
      const problem = data().unreadable[scan];
      if (problem) await backend().platform.reveal(problem.file);
    },
    async removeCur() {
      const r = host.roll();
      if (!r) return;
      if (!(await host.send({ type: 'removeFromLibrary', target: { type: 'roll', roll: r.id }, apply: true }))) return;
      host.close({ screen: 'library' });
      host.toast('Removed from library — files untouched');
    },
    setFormFocus(formFocus) {
      if (host.state().formFocus !== formFocus) host.set({ formFocus });
    },
  };
}
