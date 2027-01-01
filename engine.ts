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
