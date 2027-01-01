export type Seg = { start: number; index: number; key: string | null };

export async function call<T>(promise: Promise<string>): Promise<T> {
  const r = JSON.parse(await promise);
  if (r.failure) throw new Error(r.failure);
  return r as T;
}

export function keyText(raw: string) {
  try {
    return JSON.parse(raw) as string;
  } catch {
    return raw;
  }
}

export function path(chain: Seg[], lines: boolean) {
  const [root, ...rest] = chain;
  return rest.reduce(
    (out, s) => {
      if (s.key === null) return `${out}[${s.index}]`;
      const k = keyText(s.key);
      return /^[A-Za-z_]\w*$/.test(k) ? `${out}.${k}` : `${out}[${JSON.stringify(k)}]`;
    },
    lines ? `baris ${root.index + 1}: $` : '$',
  );
}
