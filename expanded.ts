/** Ingat cabang yang terbuka lewat urutannya, karena posisi byte bergeser setelah simpan. */
export type Node = { start: number; kind: string };
export type Window<T extends Node> = { items: T[]; more: boolean; from: number };
export type Open = { path: number[]; from: number; count: number };

const ROOT = -1;

export function remember<T extends Node>(kids: Record<number, Window<T>>): Open[] {
  const out: Open[] = [];
  const walk = (parent: number, path: number[]) => {
    const node = kids[parent];
    if (!node) return;
    out.push({ path, from: node.from, count: node.items.length });
    node.items.forEach((item, n) => walk(item.start, [...path, node.from + n]));
  };
  walk(ROOT, []);
  return out; // induk selalu mendahului anaknya
}

export async function reopen<T extends Node>(
  open: Open[],
  fetch: (parent: number, offset: number, limit: number) => Promise<{ items: T[]; more: boolean }>,
): Promise<Record<number, Window<T>>> {
  const kids: Record<number, Window<T>> = {};
  for (const { path, from, count } of open) {
    let parent = ROOT;
    let found = true;
    for (const index of path) {
      const node = kids[parent];
      const item = node?.items[index - node.from];
      if (!item || (item.kind !== 'o' && item.kind !== 'a')) {
        found = false;
        break;
      }
      parent = item.start;
    }
    if (found) kids[parent] = { ...(await fetch(parent, from, Math.max(count, 1))), from };
  }
  return kids;
}
