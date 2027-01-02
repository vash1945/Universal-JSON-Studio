import type { Drafts } from './drafts';
import { typeOf } from './value';

export type Target = { start: number; end: number; original: string; truncated: boolean };
export type Operation = { kind: 'set'; value: string } | { kind: 'replace'; find: string; replacement: string };
export type Change = { start: number; before: string; after: string };

export const MAX_TARGETS = 5000;

/** Di atas batas seluruh operasi ditolak, tidak pernah dipotong. */
export const tooMany = (count: number) => count > MAX_TARGETS;

/** Rencanakan perubahan massal tanpa menerapkannya. */
export function plan(targets: Target[], drafts: Drafts, op: Operation) {
  const next: Drafts = { ...drafts };
  const changes: Change[] = [];
  let skipped = 0;
  for (const t of targets) {
    const current = drafts[t.start]?.value;
    let before = current ?? t.original;
    let after: string;
    if (op.kind === 'set') {
      if (current === undefined && t.truncated) before = `${t.original}…`;
      after = op.value;
    } else {
      if (typeOf(before) !== 's') continue;
      // Teks yang terpotong tidak lengkap, jadi tidak boleh ditulis ulang.
      if (current === undefined && t.truncated) {
        skipped++;
        continue;
      }
      const text = JSON.parse(before) as string;
      if (!op.find || !text.includes(op.find)) continue;
      after = JSON.stringify(text.split(op.find).join(op.replacement));
    }
    if (after === before) continue;
    changes.push({ start: t.start, before, after });
    if (after === t.original && !t.truncated) delete next[t.start];
    else next[t.start] = { end: t.end, value: after };
  }
  return { next, changes, skipped };
}
