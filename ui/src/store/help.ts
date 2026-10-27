// Help (§6.13), a slice of the app store: the Help list and its pages (the
// flat-field guide, the welcome, the licences), each going back to where it
// was opened; the welcome on a first start; and Report a problem. Help's
// entries are commands (domain/help.ts), which `help.run` runs.
import { backend } from '../backend';
import type { Preferences, Reply, Request } from '../backend/contract.gen';
import { HELP_ENTRIES, reportUrl } from '../domain/help';
import type { Overlay } from './app';
import { gatherDiagnostics } from './failure';

/** Help's pages: one is open at a time, over what it was opened from. */
export type HelpPage = 'guide' | 'welcome' | 'licences';

export interface HelpState {
  /** The Help list's chosen entry. */
  helpHi: number;
  /** The overlay a page goes back to: Help, a dialog, or none. */
  helpBack: Overlay;
  /** The licences, once read; null in a build without them. */
  notices: string | null | undefined;
  /** The welcome is the first start's: it asks about new versions, nothing picked (NFR-DIST-02). */
  welcomeFirst: boolean;
}

export const initialHelp = (): HelpState => ({ helpHi: 0, helpBack: null, notices: undefined, welcomeFirst: false });

export interface HelpActions {
  openHelp(): void;
  moveHelp(by: number): void;
  chooseHelp(hi: number): void;
  /** Open a page over what's open now. */
  openHelpPage(page: HelpPage): void;
  /** Close it, back to what it was opened over. */
  closeHelpPage(): void;
  /** The new-issue page in the browser, with the diagnostics in it. */
  reportProblem(): Promise<void>;
  /** On a first start (an empty library, never welcomed): the welcome, shown once (FR-HELP-01). */
  welcomeIfFirst(): void;
}

/** What Help needs from the app store it lives in. */
export interface HelpHost {
  state(): HelpState & { overlay: Overlay };
  set(p: Partial<HelpState> & { overlay?: Overlay }): void;
  send(command: Request): Promise<Reply | null>;
  /** The library's rolls and the preferences, as the backend sent them. */
  data(): { rolls: number; preferences: Preferences | null };
}

export function helpActions(host: HelpHost): HelpActions {
  const PAGES: readonly Overlay[] = ['guide', 'welcome', 'licences'];
  return {
    openHelp() {
      host.set({ overlay: 'help' });
    },
    moveHelp(by) {
      const hi = host.state().helpHi + by;
      host.set({ helpHi: Math.max(0, Math.min(HELP_ENTRIES.length - 1, hi)) });
    },
    chooseHelp(hi) {
      host.set({ helpHi: hi });
    },
    openHelpPage(page) {
      const now = host.state().overlay;
      // A page opened from another page goes back where that one would.
      const back = PAGES.includes(now) ? host.state().helpBack : now;
      host.set({ overlay: page, helpBack: back, ...(page === 'welcome' && { welcomeFirst: false }) });
      if (page === 'licences' && host.state().notices === undefined)
        void backend()
          .platform.thirdPartyNotices()
          .then((notices) => host.set({ notices }));
    },
    closeHelpPage() {
      host.set({ overlay: host.state().helpBack, helpBack: null });
    },
    async reportProblem() {
      await backend().platform.openUrl(reportUrl(await gatherDiagnostics()));
    },
    welcomeIfFirst() {
      const { rolls, preferences } = host.data();
      if (!preferences || preferences.welcomeSeen || rolls > 0) return;
      host.set({ overlay: 'welcome', helpBack: null, welcomeFirst: true });
      // Shown once: Help opens it again.
      void host.send({ type: 'setPreferences', preferences: { ...preferences, welcomeSeen: true } });
    },
  };
}
