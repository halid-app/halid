import { useApp } from '../../store/app';

/** Bottom centre, 2.4s (the store clears it). */
export function Toast() {
  const toast = useApp((s) => s.toastMsg);
  if (!toast) return null;
  return (
    <div
      data-component="Toast"
      role="status"
      className="fixed bottom-[260px] left-1/2 z-60 -translate-x-1/2 rounded-control border border-line-popover bg-toast px-3.5 py-[9px] text-[12.5px] whitespace-nowrap text-fg shadow-[0_8px_24px_rgba(0,0,0,.5)]"
    >
      {toast}
    </div>
  );
}
