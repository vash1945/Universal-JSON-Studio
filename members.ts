/** Anggota langsung sebuah teks object/array yang sudah valid. */
export type Member = { key: string | null; value: string; start: number; valueStart: number; end: number };

const WS = /\s/;

function skipString(t: string, i: number) {
  for (i++; i < t.length && t[i] !== '"'; i++) if (t[i] === '\\') i++;
  return i + 1;
}

function skipValue(t: string, i: number) {
  let depth = 0;
  while (i < t.length) {
    const c = t[i];
    if (c === '"') i = skipString(t, i);
    else if (c === '{' || c === '[') { depth++; i++; }
    else if (c === '}' || c === ']') { depth--; i++; }
    else if (depth === 0) {
      while (i < t.length && !/[\s,}\]]/.test(t[i])) i++;
      return i;
    } else i++;
    if (depth === 0) return i;
  }
  return i;
}

export function parseMembers(text: string): Member[] {
  const object = text[0] === '{';
  const out: Member[] = [];
  let i = 1;
  for (;;) {
    while (WS.test(text[i] ?? '') || text[i] === ',') i++;
    if (i >= text.length - 1) return out;
    const start = i;
    let key: string | null = null;
    if (object) {
      const end = skipString(text, i);
      key = JSON.parse(text.slice(i, end)) as string;
      i = end;
      while (WS.test(text[i]) || text[i] === ':') i++;
    }
    const valueStart = i;
    i = skipValue(text, i);
    out.push({ key, value: text.slice(valueStart, i), start, valueStart, end: i });
  }
}

export type Edit = { value: string; removed: boolean };
export type Added = { key: string; value: string };

/**
 * Susun ulang teks. Anggota yang tidak diubah, beserta spasi dan pemisahnya,
 * disalin persis dari aslinya.
 */
export function rebuild(text: string, edits: Edit[], added: Added[]): string {
  const members = parseMembers(text);
  const object = text[0] === '{';
  const separator = (i: number) => text.slice(members[i - 1].end, members[i].start);
  let body = '';
  let count = 0;
  const append = (part: string, sep: string) => {
    body += (count++ ? sep : '') + part;
  };
  members.forEach((m, i) => {
    if (edits[i].removed) return;
    append(text.slice(m.start, m.valueStart) + edits[i].value, i ? separator(i) : ', ');
  });
  const usual = members.length > 1 ? separator(members.length - 1) : ', ';
  added.forEach((a) => append(object ? `${JSON.stringify(a.key)}: ${a.value}` : a.value, usual));
  if (!members.length) return count ? text[0] + body + text.slice(-1) : text;
  return text.slice(0, members[0].start) + body + text.slice(members[members.length - 1].end);
}
