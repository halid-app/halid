import { useEffect, useState } from 'react';
import { backend } from '../../backend';
import type { AppInfo } from '../../backend/client';
import { runCommand } from '../../commands';
import { HELP_ENTRIES } from '../../domain/help';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { KeyCap } from '../atoms';
import { DialogShell } from './Dialog';

/** The app's version and OS, once the platform has said. */
function useAppInfo(open: boolean): AppInfo | null {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    if (open && !info) void backend().platform.appInfo().then(setInfo);
  }, [open, info]);
  return info;
}

/**
 * Help and About (`F1`, FR-HELP-03): the version and the licence, then the
 * flat-field guide, the shortcuts, the welcome, Copy diagnostics, Report a
 * problem and the licences, each a command. ↑ ↓ choose, ↵ opens.
 */
export function HelpSheet() {
  const open = useApp((s) => s.overlay === 'help');
  const hi = useApp((s) => s.helpHi);
  const info = useAppInfo(open);
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Help"
      focusId={IDS.dialogPrimary.help}
      component="HelpSheet"
      screenLabel="Help"
      className="flex max-h-[calc(100vh-64px)] w-[560px] max-w-[calc(100vw-64px)] flex-col rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-[22px] pt-5 pb-3.5">
        <span className="text-[17px] font-semibold">Halid</span>
        <span data-part="version" className="font-mono text-small text-fg-tertiary">
          {info ? `${info.version} · ${info.os}` : ''}
        </span>
        <div className="flex-1" />
        <button type="button" onClick={close} className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg">
          Close {keyLabel('dialog.close')}
        </button>
      </div>
      <div className="flex-none px-[22px] pt-3 text-small leading-normal text-fg-secondary">
        Free software under the MIT or Apache 2.0 licence. Everything runs on this computer: nothing is sent unless you
        send it.
      </div>
      <div
        id={IDS.dialogPrimary.help}
        tabIndex={-1}
        role="listbox"
        aria-label="Help"
        aria-activedescendant={`help-${hi}`}
        className="min-h-0 overflow-auto px-[22px] pt-3 pb-4 outline-none"
      >
        {HELP_ENTRIES.map((e, i) => {
          const keys = keyLabel(e.command);
          return (
            <div
              key={e.command}
              id={`help-${i}`}
              role="option"
              tabIndex={-1}
              aria-selected={i === hi}
              aria-current={i === hi || undefined}
              data-command={e.command}
              onClick={() => {
                useApp.getState().chooseHelp(i);
                runCommand('help.run');
              }}
              className={cn(
                'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)_auto] items-center gap-x-2.5 border-b border-line-subtle py-2 pr-1',
                i === hi && 'bg-job-selected',
              )}
            >
              <span
                aria-hidden
                className={cn('font-mono text-[11px] font-semibold', i === hi ? 'text-accent' : 'text-transparent')}
              >
                ▸
              </span>
              <span className="min-w-0">
                <span className="block text-[13px] text-fg">{e.label}</span>
                <span className="block truncate text-small text-fg-tertiary">{e.note}</span>
              </span>
              {keys && <KeyCap size="md">{keys}</KeyCap>}
            </div>
          );
        })}
      </div>
      <div className="flex-none border-t border-line-subtle px-[22px] py-2.5 font-mono text-[10.5px] text-fg-muted">
        {keyLabel('help.previous')} {keyLabel('help.next')} choose · {keyLabel('help.run')} open ·{' '}
        {keyLabel('dialog.close')} close
      </div>
    </DialogShell>
  );
}
