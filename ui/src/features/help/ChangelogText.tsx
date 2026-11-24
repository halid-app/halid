import type { ReactNode } from 'react';
import Markdown, { type Components } from 'react-markdown';
import { backend } from '../../backend';
import { linkTarget, type ChangelogVersion } from '../../domain/changelog';
import { showDay } from '../../domain/dates';
import { Badge } from '../../ui';

const TEXT = 'text-control leading-[1.6] text-pretty text-fg-secondary';

/** A section of a release (Features, Fixes): a label and a rule, as the library's groups have. */
function SectionLabel({ children }: { children?: ReactNode }) {
  return (
    <h4 className="flex items-center gap-3 pt-1 font-mono text-label font-semibold tracking-[.16em] text-fg-muted uppercase">
      {children}
      <span aria-hidden className="h-px flex-1 bg-line-subtle" />
    </h4>
  );
}

function ChangeHeading({ children }: { children?: ReactNode }) {
  return (
    // eslint-disable-next-line no-restricted-syntax -- a change's heading in the notes, between body and heading
    <h5 className="pt-1 text-[13.5px] leading-snug font-semibold text-fg">{children}</h5>
  );
}

const COMPONENTS: Components = {
  // Knope writes `###` for the sections and `####` for a change with a body; a change file's own headings sit under it.
  h1: ChangeHeading,
  h2: ChangeHeading,
  h3: SectionLabel,
  h4: ChangeHeading,
  h5: ChangeHeading,
  h6: ChangeHeading,
  p({ node, children }) {
    // A paragraph that's only bold text labels the lines under it.
    const only = node?.children.length === 1 ? node.children[0] : null;
    if (only?.type === 'element' && only.tagName === 'strong')
      return <p className="pt-1.5 text-control font-semibold text-fg">{children}</p>;
    return <p className={TEXT}>{children}</p>;
  },
  ul: ({ children }) => <ul className="flex flex-col gap-1.5">{children}</ul>,
  ol: ({ children }) => <ol className={`flex list-decimal flex-col gap-1.5 pl-5 ${TEXT}`}>{children}</ol>,
  li: ({ children }) => (
    <li
      className={`relative pl-4 ${TEXT} before:absolute before:top-[.62em] before:left-1 before:size-1 before:rounded-full before:bg-fg-muted [&>ul]:mt-1.5`}
    >
      {children}
    </li>
  ),
  strong: ({ children }) => <strong className="font-semibold text-fg">{children}</strong>,
  code: ({ children }) => (
    <code className="rounded-control bg-raised px-1 py-px font-mono text-meta text-fg">{children}</code>
  ),
  pre: ({ children }) => (
    <pre className="overflow-auto rounded-control bg-app p-2.5 [&>code]:bg-transparent">{children}</pre>
  ),
  blockquote: ({ children }) => <blockquote className="border-l-2 border-line-strong pl-3">{children}</blockquote>,
  hr: () => <hr className="border-line-subtle" />,
  a({ href, children }) {
    const url = href ? linkTarget(href) : null;
    if (!url) return <span className="text-fg">{children}</span>;
    return (
      <button
        type="button"
        title={url}
        onClick={() => void backend().platform.openUrl(url)}
        className="text-fg underline decoration-line-strong underline-offset-2 hover:decoration-fg focus-visible:focus-ring"
      >
        {children}
      </button>
    );
  },
};

/**
 * Changelog Markdown (NFR-DIST-02), in the app's type. No images and no HTML:
 * notes come over the network, and an image would be a request nobody asked
 * for (NFR-PRIV-01). A link opens in the browser when it's to Halid's GitHub.
 */
export function ChangelogMarkdown({ children }: { children: string }) {
  return (
    <div className="flex flex-col gap-2.5">
      <Markdown components={COMPONENTS} skipHtml disallowedElements={['img']}>
        {children}
      </Markdown>
    </div>
  );
}

/**
 * Versions of the changelog, in its order: each its heading, then its
 * changes. `current` marks the version that runs. `headings` false leaves
 * them out, for one version a title already names.
 */
export function ChangelogText({
  versions,
  current,
  headings = true,
}: {
  versions: readonly ChangelogVersion[];
  current?: string;
  headings?: boolean;
}) {
  return (
    <div data-component="ChangelogText" className="flex flex-col">
      {versions.map((v) => (
        <section
          key={v.version}
          data-version={v.version}
          className="flex flex-col gap-3 border-t border-line-subtle pt-5 pb-6 first:border-t-0 first:pt-0 last:pb-0"
        >
          {headings && (
            <header className="flex items-baseline gap-2.5">
              <h3 className="text-dialog-title font-semibold text-fg">Halid {v.version}</h3>
              {v.date && <span className="text-small text-fg-tertiary">{showDay(v.date)}</span>}
              {v.version === current && (
                <Badge tone="info" size="sm" className="self-center">
                  THIS VERSION
                </Badge>
              )}
            </header>
          )}
          <ChangelogMarkdown>{v.lines.join('\n')}</ChangelogMarkdown>
        </section>
      ))}
    </div>
  );
}
