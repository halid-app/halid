// "Locate…" (FR-LIB-11), a slice of the app store: an offline scan, a folder
// picked for it, and what the core made of it — back online (and the other
// scans found with it), or refused, with what it expected and found.
import { backend, CommandFailure } from '../backend';
import type { RollId, ScanBrief, ScanId } from '../backend/contract.gen';
import { backOnlineText, stateWrittenText } from '../domain/relink';
import { findScan } from '../domain/rolls';
import { useData } from './data';
import { errorText } from './messages';
import type { OverlayHost } from './overlays';
import type { SliceHost } from './slice';

export interface Relink {
  roll: RollId;
  scan: ScanId;
  /** The folder last picked. */
  path: string;
  /** Refused: the scan expected, and what the folder holds. */
  refused: { expected: ScanBrief; found: ScanBrief } | null;
  /** The other offline scans found where they moved with it, and relinked too. */
  others: ScanId[];
}

export interface RelinkState {
  relink: Relink | null;
}

export const initialRelink = (): RelinkState => ({ relink: null });

export interface RelinkActions {
  /** Locate…: the roll's offline scan, in a folder picked for it. */
  locate(roll: RollId): Promise<void>;
  /** Choose another folder…, after a refusal. */
  locateAgain(): Promise<void>;
  /** Import as a new scan instead: the refused folder, into the roll. */
  importInstead(): void;
}

export interface RelinkHost
  extends SliceHost<RelinkState>, OverlayHost<'relinkNotice' | 'relinkError', Partial<RelinkState>> {
  /** Import `path` as a new scan of `roll`. */
  importInto(roll: RollId, path: string): void;
}

const data = () => useData.getState();

export function relinkActions(host: RelinkHost): RelinkActions {
  const pick = async (roll: RollId, scan: ScanId) => {
    const r = data().rolls[roll];
    const lastSeen = findScan(data().rolls, scan)?.entry.path;
    if (!r || !lastSeen) return;
    const path = await backend().platform.chooseFolder({ near: lastSeen, locate: r.name });
    if (path) await relinkTo(roll, scan, path);
  };

  const relinkTo = async (roll: RollId, scan: ScanId, path: string) => {
    const name = data().rolls[roll]?.name ?? '';
    try {
      const reply = await backend().call({ type: 'relinkScan', scan, path });
      if (reply.type !== 'relinked') return;
      if (reply.others.length) {
        host.open('relinkNotice', { relink: { roll, scan, path, refused: null, others: reply.others } });
        return;
      }
      host.close();
      const files = findScan(data().rolls, scan)?.entry.summary?.frames.length ?? 0;
      host.toast(reply.wroteState ? stateWrittenText(name, files) : backOnlineText(name, path));
    } catch (e) {
      if (!(e instanceof CommandFailure)) throw e;
      if (e.error.type === 'notThisScan') {
        const { expected, found } = e.error;
        host.open('relinkError', { relink: { roll, scan, path, refused: { expected, found }, others: [] } });
        return;
      }
      host.close();
      const text = errorText(e.error);
      if (text) host.toast(text);
    }
  };

  return {
    async locate(roll) {
      const r = data().rolls[roll];
      const scan = r?.scans.find((s) => data().offline[s.id]);
      if (!r || !scan) return;
      await pick(roll, scan.id);
    },
    async locateAgain() {
      const relink = host.state().relink;
      host.close();
      if (relink) await pick(relink.roll, relink.scan);
    },
    importInstead() {
      const relink = host.state().relink;
      host.close();
      if (relink) host.importInto(relink.roll, relink.path);
    },
  };
}
