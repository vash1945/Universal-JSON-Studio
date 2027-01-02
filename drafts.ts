export type Draft = { end: number; value: string; box?: boolean };
export type Drafts = Record<number, Draft>;
export type History = { past: Drafts[]; now: Drafts; future: Drafts[] };

const LIMIT = 50;
export const empty: History = { past: [], now: {}, future: [] };

/** Satu langkah yang bisa di-undo, sebesar apa pun isinya. */
export const push = (h: History, now: Drafts): History => ({ past: [...h.past, h.now].slice(-LIMIT), now, future: [] });

export const undo = (h: History): History =>
  h.past.length ? { past: h.past.slice(0, -1), now: h.past[h.past.length - 1], future: [h.now, ...h.future] } : h;

export const redo = (h: History): History =>
  h.future.length ? { past: [...h.past, h.now], now: h.future[0], future: h.future.slice(1) } : h;
