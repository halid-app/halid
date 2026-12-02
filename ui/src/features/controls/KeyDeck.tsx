import type { DeckKey, KeyPanel, Row } from '../../controls/rows';
import type { LabControl } from '../../backend/contract.gen';
import { StepKey } from '../../ui';
import { DeckControl } from './DeckControl';

/** Its dot says which way it moves the picture; its tip says it in words, as Edit's buttons do. */
function Key({ k, name, up, deckKey }: { k: LabControl; name: string; up: boolean; deckKey: DeckKey }) {
  return (
    <StepKey
      k={k}
      up={up}
      more={deckKey.more}
      cap={deckKey.cap}
      changed={deckKey.changed}
      lead="key"
      title={`${name} ${up ? '+' : '−'} (${deckKey.cap}) · ${deckKey.effect}`}
    />
  );
}

function Hand({ panel }: { panel: KeyPanel }) {
  return (
    <div data-part={panel.title} className="flex min-w-0 flex-col gap-2 px-3 first:pl-0 last:pr-0">
      <span className="font-mono text-badge font-semibold tracking-[.12em] text-fg-muted">{panel.title}</span>
      <div className="grid min-w-0 grid-cols-[repeat(3,minmax(0,1fr))] gap-2">
        {panel.steps.map(({ k, name, up, down }) => (
          <div key={k} data-component="KeyColumn" className="flex min-w-0 flex-col items-center gap-1.5">
            <span className="text-meta whitespace-nowrap text-fg-secondary">{name}</span>
            <Key k={k} name={name} up deckKey={up} />
            <Key k={k} name={name} up={false} deckKey={down} />
          </div>
        ))}
      </div>
      {panel.sign && <DeckControl control={panel.sign} labelWidth="basis-full" />}
    </div>
  );
}

/** The correction keys as Edit's Lab tab lays them out, a hand a side: each + key over its − key. */
export function KeyDeck({ row }: { row: Extract<Row, { type: 'keys' }> }) {
  return (
    <div data-component="KeyDeck" className="grid flex-none grid-cols-2 divide-x divide-line-subtle py-1">
      {row.panels.map((p) => (
        <Hand key={p.title} panel={p} />
      ))}
    </div>
  );
}
