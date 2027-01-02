import { FlpButton } from '@flippico/design-system/button';
import { FlpModal } from '@flippico/design-system/modal';
import { FlpOption } from '@flippico/design-system/option';
import { FlpOptionGroup, FlpSelect } from '@flippico/design-system/select';
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';

import { readSkillFile } from '../api';
import type { SkillDetail, SkillFile, SkillFinding } from '../api';
import { settle } from '../loaded';
import type { Loaded } from '../loaded';
import { ruleText } from '../rules';
import { count, formatNumber, visible } from '../skills';
import { IconButton } from './IconButton';
import { SeverityBadge } from './SeverityBadge';

// Where the review opens. Without a line, at the top of the file.
export interface Spot {
  file: string;
  line?: number;
}

type Marks = Map<number, SkillFinding[]>;

const NO_MARKS: Marks = new Map();

// The findings of each file by line, the worst first, and every such line in that order.
function marksOf(findings: SkillFinding[]) {
  const files = new Map<string, Marks>();
  const spots: Required<Spot>[] = [];
  for (const finding of findings) {
    const { file, line } = finding;
    if (line === null) continue;
    let marks = files.get(file);
    if (!marks) files.set(file, (marks = new Map()));
    const found = marks.get(line);
    if (found) {
      found.push(finding);
    } else {
      marks.set(line, [finding]);
      spots.push({ file, line });
    }
  }
  return { files, spots };
}

// Apart from the current line, so that a step never draws a long file again.
const Lines = memo(function Lines({ text, marks }: { text: string; marks: Marks }) {
  return text.split('\n').map((line, index) => {
    const found = marks.get(index + 1);
    const content = visible(line.replace(/\r$/, ''));
    return (
      <div key={index} className="code-line" data-line={index + 1} data-severity={found?.[0]?.severity}>
        <span>{found ? <mark>{content}</mark> : content}</span>
        {found && (
          <ul className="line-findings" role="list">
            {found.map(({ rule, severity }, each) => (
              <li key={each}>
                <SeverityBadge severity={severity} />
                {visible(ruleText(rule).title)}
              </li>
            ))}
          </ul>
        )}
      </div>
    );
  });
});

const problems = {
  'too-large': 'This file is too large to show. Ares AI doesn’t search files of this size either.',
  'not-text': 'This file isn’t text, so it can’t be shown. Ares AI doesn’t search it either.',
} as const;

interface Props {
  skill: SkillDetail;
  start: Spot;
  onClosed: () => void;
}

export function SkillReview({ skill, start, onClosed }: Props) {
  const { id, files, findings } = skill;
  const [open, setOpen] = useState(true);
  const [spot, setSpot] = useState(start);
  const [loaded, setLoaded] = useState<Loaded<SkillFile> & { file?: string }>({});
  const [attempt, setAttempt] = useState(0);
  const code = useRef<HTMLDivElement>(null);
  const { files: marked, spots } = useMemo(() => marksOf(findings), [findings]);

  const { file, line } = spot;
  // The findings are new when the skill has changed, so the text must be too.
  useEffect(() => {
    let isCurrent = true;
    void settle(readSkillFile(id, file)).then((next) => {
      if (isCurrent) setLoaded({ ...next, file });
    });
    return () => {
      isCurrent = false;
    };
  }, [id, file, findings, attempt]);

  const { value, error } = loaded.file === file ? loaded : {};
  const text = value?.kind === 'text' ? value.text : undefined;

  useLayoutEffect(() => {
    const box = code.current;
    if (!box || text === undefined) return;
    const row = line === undefined ? null : box.querySelector<HTMLElement>(`[data-line="${line}"]`);
    if (!row) {
      box.scrollTop = 0;
      return;
    }
    row.dataset.current = '';
    const { top, height } = row.getBoundingClientRect();
    const view = box.getBoundingClientRect();
    box.scrollTop += top - view.top - Math.max(0, (view.height - height) / 3);
    return () => {
      delete row.dataset.current;
    };
  }, [text, line, file]);

  const position = spots.findIndex((each) => each.file === file && each.line === line);
  const step = (by: number) => {
    const next = position < 0 ? (by > 0 ? 0 : spots.length - 1) : position + by;
    const target = spots[(next + spots.length) % spots.length];
    if (target) setSpot(target);
  };
  const withMarks = files.filter((path) => marked.has(path));
  const others = files.filter((path) => !marked.has(path));
  const option = (path: string) => {
    const size = marked.get(path)?.size;
    return (
      <FlpOption key={path} value={String(files.indexOf(path))}>
        {visible(path) + (size ? ` (${formatNumber(size)})` : '')}
      </FlpOption>
    );
  };

  return (
    <FlpModal
      className="review-dialog"
      open={open}
      label={`Review ${visible(skill.name)}`}
      onFlpRequestClose={() => setOpen(false)}
      onFlpAfterHide={onClosed}
    >
      <div className="review">
        <div className="review-bar">
          {/* The value of an option can't have spaces, so it is the place of the file in the list. */}
          <FlpSelect
            className="review-file"
            size="small"
            aria-label="File"
            value={String(files.indexOf(file))}
            onFlpChange={(event) => {
              const next = files[Number((event.target as HTMLElement & { value: string }).value)];
              if (next !== undefined) setSpot({ file: next });
            }}
          >
            {withMarks.length > 0 && <FlpOptionGroup label="With highlighted lines">{withMarks.map(option)}</FlpOptionGroup>}
            {others.length > 0 && (
              <FlpOptionGroup label={withMarks.length > 0 ? 'Other files' : 'Files'}>{others.map(option)}</FlpOptionGroup>
            )}
          </FlpSelect>
          <span className="muted small review-count" role="status">
            {spots.length === 0
              ? 'No highlighted lines'
              : position < 0
                ? count(spots.length, 'highlighted line', 'highlighted lines')
                : `${formatNumber(position + 1)} of ${formatNumber(spots.length)}, line ${line}`}
          </span>
          {spots.length > 0 && (
            <div className="review-steps">
              <IconButton label="Previous highlighted line" icon="back" onClick={() => step(-1)} />
              <IconButton label="Next highlighted line" icon="chevron" onClick={() => step(1)} />
            </div>
          )}
        </div>
        <div
          ref={code}
          className="code"
          role="region"
          aria-label={visible(file)}
          aria-busy={!value && error === undefined}
          tabIndex={0}
          dir="ltr"
        >
          {text !== undefined ? (
            <Lines text={text} marks={marked.get(file) ?? NO_MARKS} />
          ) : value && value.kind !== 'text' ? (
            <p className="muted code-note">{problems[value.kind]}</p>
          ) : (
            error !== undefined && (
              <div className="code-note">
                <p className="muted">{error}</p>
                <FlpButton size="s" onClick={() => setAttempt(attempt + 1)}>
                  Try again
                </FlpButton>
              </div>
            )
          )}
        </div>
        <p className="muted small">
          This is text from the skill, not from Ares AI. A file without highlighted lines isn’t proven harmless.
        </p>
      </div>
    </FlpModal>
  );
}
