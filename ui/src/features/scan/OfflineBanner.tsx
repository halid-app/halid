import { runCommand } from '../../commands';
import { useCurRoll, useOpen } from '../../store/hooks';

/** Above Review's frames in every layout while the scan's drive isn't connected (FR-LIB-11). */
export function OfflineBanner() {
  const roll = useCurRoll();
  const offline = useOpen()?.offline;
  if (!offline || !roll) return null;
  return (
    <div data-component="OfflineBanner" className="flex justify-center pt-3">
      <div className="flex h-7.5 items-center gap-3 rounded-control border border-line-strong bg-app pr-1.5 pl-3 text-small text-fg-secondary">
        Drive not connected — cached thumbnails, review disabled
        <button
          type="button"
          onClick={() => runCommand('roll.locate', { id: roll.id })}
          className="h-5.5 rounded-control border border-line-strong px-2.5 text-meta text-fg"
        >
          Locate…
        </button>
      </div>
    </div>
  );
}
