import { useEffect, useRef, useState } from 'react';
import { FlatList, Pressable, ScrollView, View, StyleSheet } from 'react-native';
import { Button, Text, themed, Chip } from './ui';
import Bulk from './Bulk';
import type { Drafts } from './drafts';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { call, keyText, path, type Seg } from './engine';

const PAGE = 100;
const SLOT = 1;
const ORDERS = ['Urutan file', 'Per key', 'A → Z', 'Z → A'];

type Hit = { kind: string; original: string; truncated: boolean; end: number; chain: Seg[] };
type Step = { hits: Hit[]; done: boolean; scanned: number; peakMb: number; names: [string, number][]; namesFull: boolean };
type Item = { key: string | null; start: number; end: number; kind: string; preview: string; truncated: boolean };
type Props = {
  uri: string;
  lines: boolean;
  edits: Drafts;
  patches: string;
  reload: number;
  disabled: boolean;
  onEdit: (item: Item) => void;
  onPick: (chain: Seg[]) => void;
  locked: boolean;
  onBulk: (next: Drafts) => void;
};

export default function Collect({ uri, lines, edits, patches, reload, disabled, onEdit, onPick, locked, onBulk }: Props) {
  const [bulk, setBulk] = useState(false);
  const styles = useStyles();
  const [names, setNames] = useState<[string, number][]>([]);
  const [keys, setKeys] = useState<string[]>([]);
  const [order, setOrder] = useState(0);
  const [hits, setHits] = useState<Hit[]>([]);
  const [info, setInfo] = useState('Muat daftar key, pilih, lalu Kumpulkan.');
  const [running, setRunning] = useState(false);
  const [more, setMore] = useState(false);
  const run = useRef(0);
  // Kelompok key yang dipindai bergantian ("Per key": satu key per kelompok).
  const job = useRef<{ groups: string[][]; at: number; sort: number; open: boolean } | null>(null);

  const start = (sort: number, group: string[], types: string) =>
    call(Engine.searchStart(uri, '', false, false, types, patches, [sort, ...group].join('\u0000')));

  const guard = async (task: (id: number) => Promise<void>) => {
    const id = ++run.current;
    setRunning(true);
    setMore(false);
    try {
      await task(id);
    } catch (e) {
      if (id === run.current) setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      if (id === run.current) setRunning(false);
    }
  };

  const discover = () =>
    guard(async (id) => {
      job.current = null;
      setHits([]);
      // Tipe "!" tidak cocok dengan apa pun: hanya nama key yang dikumpulkan.
      await start(0, [''], '!');
      let r: Step;
      do {
        if (id !== run.current) return;
        r = await call<Step>(Engine.searchStep(SLOT, PAGE));
        if (id !== run.current) return;
        setInfo(`Membaca key: ${(r.scanned / 1e6).toFixed(0)} MB`);
      } while (!r.done);
      setNames(r.names);
      setKeys((k) => k.filter((x) => r.names.some(([n]) => n === x)));
      setInfo(`${r.names.length} key${r.namesFull ? ' (dibatasi 1000)' : ''}`);
    });

  const page = () =>
    guard(async (id) => {
      const j = job.current;
      if (!j) return;
      let found: Hit[] = [];
      setHits([]);
      while (j.at < j.groups.length && found.length < PAGE) {
        if (!j.open) {
          await start(j.sort, j.groups[j.at], '');
          j.open = true;
        }
        if (id !== run.current) return;
        const r = await call<Step>(Engine.searchStep(SLOT, PAGE - found.length));
        if (id !== run.current) return;
        found = found.concat(r.hits);
        setHits(found);
        setInfo(`${found.length} nilai di halaman ini · ${(r.scanned / 1e6).toFixed(0)} MB · puncak ${r.peakMb} MB`);
        if (r.done) {
          j.at++;
          j.open = false;
        }
      }
      setMore(j.at < j.groups.length);
    });

  const collect = () => {
    const groups = order === 1 ? keys.map((k) => [k]) : [keys];
    job.current = { groups, at: 0, sort: order < 2 ? 0 : order - 1, open: false };
    page();
  };

  const cancel = () => {
    run.current++;
    job.current = null;
    setRunning(false);
    setMore(false);
    setInfo('Dibatalkan.');
  };

  // Posisi byte berubah setelah simpan/pulihkan: kumpulkan ulang.
  useEffect(() => {
    if (job.current) collect();
  }, [reload]);

  return (
    <View style={styles.fill}>
      <View style={styles.row}>
        <Button title="Muat daftar key" onPress={discover} disabled={disabled || running} />
        <Button title="Batal" onPress={cancel} disabled={!running} />
      </View>
      <ScrollView style={styles.keys} contentContainerStyle={styles.row} nestedScrollEnabled>
        {names.map(([name, count]) => (
          <Chip
            key={name}
            label={`${keys.includes(name) ? `${keys.indexOf(name) + 1}. ` : ''}${name || '""'} (${count})`}
            on={keys.includes(name)}
            press={() => setKeys(keys.includes(name) ? keys.filter((k) => k !== name) : [...keys, name])}
          />
        ))}
      </ScrollView>
      <View style={styles.row}>
        {ORDERS.map((label, i) => (
          <Chip key={label} label={label} on={order === i} press={() => setOrder(i)} />
        ))}
      </View>
      <View style={styles.row}>
        <Button title="Kumpulkan" onPress={collect} disabled={disabled || running || !keys.length} />
        <Button title="Berikutnya" onPress={page} disabled={disabled || !more} />
        <Button title="Edit massal" onPress={() => { cancel(); setInfo(''); setBulk(true); }} disabled={disabled || locked || running || !keys.length} />
      </View>
      {bulk && (
        <Bulk
          slot={SLOT}
          lines={lines}
          drafts={edits}
          begin={() => start(0, keys, '')}
          onClose={() => setBulk(false)}
          onApply={(next) => { setBulk(false); onBulk(next); }}
        />
      )}
      <Text>{info}</Text>
      <FlatList
        data={hits}
        extraData={edits}
        keyExtractor={(h) => String(h.chain[h.chain.length - 1].start)}
        renderItem={({ item: h }) => {
          const last = h.chain[h.chain.length - 1];
          const box = h.kind === 'o' || h.kind === 'a';
          const draft = edits[last.start];
          return (
            <View style={styles.hit}>
              <Pressable
                disabled={disabled}
                onPress={() =>
                  box
                    ? onPick(h.chain)
                    : onEdit({ key: last.key, start: last.start, end: h.end, kind: h.kind, preview: h.original, truncated: h.truncated })
                }
              >
                <Text style={styles.key}>{last.key === null ? '' : keyText(last.key)}</Text>
                <Text numberOfLines={3} style={draft && styles.draft}>
                  {box ? (h.kind === 'o' ? '{ }' : '[ ]') : (draft?.value ?? h.original) + (h.truncated ? '…' : '')}
                </Text>
              </Pressable>
              <Text style={styles.path} onPress={() => !disabled && onPick(h.chain)}>
                {path(h.chain, lines)} ↗
              </Text>
            </View>
          );
        }}
      />
    </View>
  );
}

const useStyles = themed((c) => ({
  fill: { flex: 1, gap: 8 },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  keys: { maxHeight: 130, flexGrow: 0 },
  hit: { paddingVertical: 8, gap: 2, borderBottomWidth: StyleSheet.hairlineWidth, borderColor: c.line },
  key: { fontWeight: 'bold' },
  draft: { color: c.draft },
  path: { color: c.primary, paddingVertical: 4 },
}));
