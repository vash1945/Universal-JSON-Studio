export type Token = { text: string; kind: 'key' | 'string' | 'number' | 'word' | 'punct' | 'plain' };

const TOKEN = /("(?:\\.|[^"\\])*("?))|(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|(true|false|null)|([{}[\]:,])|(\s+|[^"\s{}[\]:,\d-tfn]+|.)/g;
const REST = /^(?:\\.|[^"\\])*"?/;

/** Warnai satu baris; `inString` = baris ini dimulai di tengah string. */
export function highlight(line: string, inString: boolean): Token[] {
  const out: Token[] = [];
  let from = 0;
  if (inString) {
    const head = REST.exec(line)?.[0] ?? '';
    out.push({ text: head, kind: 'string' });
    from = head.length;
  }
  TOKEN.lastIndex = from;
  for (let m = TOKEN.exec(line); m; m = TOKEN.exec(line)) {
    const kind = m[1]
      ? m[2] && /^\s*:/.test(line.slice(TOKEN.lastIndex)) ? 'key' : 'string'
      : m[3] ? 'number' : m[4] ? 'word' : m[5] ? 'punct' : 'plain';
    out.push({ text: m[0], kind });
  }
  return out;
}
