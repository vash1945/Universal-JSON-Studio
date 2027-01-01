export type Item = { key: string | null; start: number; end: number; kind: string; preview: string; truncated: boolean };
export type Row = { item: Item; index: number; members: Item[]; cut: boolean };

const isBox = (i: Item) => i.kind === 'o' || i.kind === 'a';
export const VALUE = '(nilai)';

function name(raw: string) {
  try {
    return JSON.parse(raw) as string;
  } catch {
    return raw;
  }
}

/**
 * Kolom = gabungan semua key di halaman ini, urut kemunculan. Tidak ada data
 * yang dibuang: key kembar mendapat kolom "nama (2)", elemen bukan object/array
 * masuk kolom "(nilai)".
 */
export function buildTable(rows: Row[]) {
  const columns: string[] = [];
  const seen = new Set<string>();
  const cells = rows.map((row) => {
    const out = new Map<string, Item>();
    const put = (column: string, item: Item) => {
      let unique = column;
      for (let n = 2; out.has(unique); n++) unique = `${column} (${n})`;
      out.set(unique, item);
      if (!seen.has(unique)) {
        seen.add(unique);
        columns.push(unique);
      }
    };
    if (isBox(row.item)) {
      row.members.forEach((m, i) => put(m.key === null ? `[${i}]` : name(m.key), m));
    } else {
      put(VALUE, row.item);
    }
    return out;
  });
  return { columns, cells };
}
