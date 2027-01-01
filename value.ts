export type Type = 's' | 'n' | 'b' | 'z';

const NUMBER = /^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?$/;

export const typeOf = (raw: string): Type =>
  raw.startsWith('"') ? 's' : raw === 'true' || raw === 'false' ? 'b' : raw === 'null' ? 'z' : 'n';

/** Isi editor untuk sebuah nilai JSON mentah. */
export const decode = (raw: string): string => (typeOf(raw) === 's' ? (JSON.parse(raw) as string) : raw);

/**
 * Teks JSON dari isi editor, atau null bila tidak sah. String yang tidak diubah
 * dikembalikan persis seperti aslinya agar escape tetap utuh. Angka tidak
 * pernah diubah menjadi number JavaScript.
 */
export function encode(type: Type, text: string, original: string): string | null {
  if (type === 'z') return 'null';
  if (type === 'b') return text === 'true' ? 'true' : 'false';
  if (type === 'n') return NUMBER.test(text.trim()) ? text.trim() : null;
  return typeOf(original) === 's' && decode(original) === text ? original : JSON.stringify(text);
}
