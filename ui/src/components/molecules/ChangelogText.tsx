import type { ReactNode } from 'react';
import { blocks, spans, type Block, type ChangelogVersion } from '../../domain/changelog';
import { showDay } from '../../domain/dates';

function Inline({ text }: { text: string }) {
  return (
    <>
      {spans(text).map((s, i) =>
        s.style === 'bold' ? (
          <strong key={i} className="font-semibold text-fg">
            {s.text}
          </strong>
        ) : s.style === 'italic' ? (
          <em key={i}>{s.text}</em>
        ) : s.style === 'code' ? (
          <code key={i} className="font-mono text-[11.5px] text-fg">
            {s.text}
          </code>
        ) : (
          <span key={i}>{s.text}</span>
        ),
      )}
    </>
  );
}

/** A version's blocks, its list items gathered into lists. */
function Body({ list }: { list: Block[] }) {
  const out: ReactNode[] = [];
  for (let i = 0; i < list.length;) {
    const b = list[i];
    if (b.kind === 'item') {
      const items: Block[] = [];
      while (list[i]?.kind === 'item') items.push(list[i++]);
      out.push(
        <ul key={i} className="flex list-disc flex-col gap-1 pl-5 text-[12.5px] leading-normal text-fg-secondary">
          {items.map((it, j) => (
            <li key={j}>
              <Inline text={it.text} />
            </li>
          ))}
        </ul>,
      );
      continue;
    }
    out.push(
      b.kind === 'section' ? (
        <span key={i} className="pt-1 font-mono text-label font-semibold tracking-[.16em] text-fg-muted">
          {b.text.toUpperCase()}
        </span>
      ) : b.kind === 'change' ? (
        <span key={i} className="text-[13px] font-semibold text-fg">
          <Inline text={b.text} />
        </span>
      ) : (
        <p key={i} className="text-[12.5px] leading-normal text-pretty text-fg-secondary">
          <Inline text={b.text} />
        </p>
      ),
    );
    i++;
  }
  return <>{out}</>;
}

/**
 * Versions of the changelog (NFR-DIST-02), in its order: each its heading,
 * then its changes. `headings` false leaves them out, for one version a title
 * already names.
 */
export function ChangelogText({
  versions,
  headings = true,
}: {
  versions: readonly ChangelogVersion[];
  headings?: boolean;
}) {
  return (
    <div data-component="ChangelogText" className="flex flex-col gap-6">
      {versions.map((v) => (
        <section key={v.version} data-version={v.version} className="flex flex-col gap-2">
          {headings && (
            <div className="flex items-baseline gap-2.5">
              <span className="text-[15px] font-semibold text-fg">Halid {v.version}</span>
              {v.date && <span className="text-small text-fg-tertiary">{showDay(v.date)}</span>}
            </div>
          )}
          <Body list={blocks(v.lines)} />
        </section>
      ))}
    </div>
  );
}
