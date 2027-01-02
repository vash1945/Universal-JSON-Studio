import { useEffect, useRef, useState } from 'react';
import { FlatList, Pressable, View, StyleSheet } from 'react-native';
import { Button, Text, TextInput, themed, Chip } from './ui';
import Bulk from './Bulk';
import type { Drafts } from './drafts';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { call, path, type Seg } from './engine';

const PAGE = 100;
const TYPES = [['s', 'String'], ['n', 'Number'], ['b', 'Boolean'], ['z', 'Null'], ['o', 'Object'], ['a', 'Array']];

type Hit = { kind: string; preview: string; truncated: boolean; chain: Seg[] };
type Step = { hits: Hit[]; done: boolean; scanned: number; skipped: number; peakMb: number };
type Props = {
  uri: string;
  lines: boolean;
  drafts: string;
  version: number;
  disabled: boolean;
  onPick: (chain: Seg[]) => void;
  edits: Drafts;
  locked: boolean;
  onBulk: (next: Drafts) => void;
};

export default function Search({ uri, lines, drafts, version, disabled, onPick, edits, locked, onBulk }: Props) {
  const [bulk, setBulk] = useState(false);
  const styles = useStyles();
  const [text, setText] = useState('');
  const [inKey, setInKey] = useState(true);
  const [inValue, setInValue] = useState(true);
  const [types, setTypes] = useState('');
  const [hits, setHits] = useState<Hit[]>([]);
  const [info, setInfo] = useState('');
  const [running, setRunning] = useState(false);
  const [more, setMore] = useState(false);
  // Nomor urut: langkah milik pencarian lama diabaikan.
  const run = useRef(0);
  const query = useRef<[string, boolean, boolean, string] | null>(null);

  const go = async (restart: boolean) => {
    const id = ++run.current;
    setRunning(true);
    setMore(false);
    setHits([]);
    try {
      if (restart && query.current) await call(Engine.searchStart(uri, ...query.current, drafts, ''));
      if (id !== run.current) return;
      let page: Hit[] = [];
      let r: Step;
      do {
        r = await call<Step>(Engine.searchStep(0, PAGE - page.length));
        if (id !== run.current) return;
        page = page.concat(r.hits);
        setHits(page);
        setInfo(
          `${r.done ? 'Selesai' : 'Mencari'}: ${(r.scanned / 1e6).toFixed(0)} MB, ${page.length} hasil di halaman ini, puncak ${r.peakMb} MB` +
            (r.skipped ? `, ${r.skipped} record rusak dilewati` : ''),
        );
      } while (!r.done && page.length < PAGE);
      setMore(!r.done);
    } catch (e) {
      if (id === run.current) setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      if (id === run.current) setRunning(false);
    }
  };

  const start = () => {
    query.current = [text, inKey, inValue, types];
    go(true);
  };

  const cancel = () => {
    run.current++;
    query.current = null;
    setRunning(false);
    setMore(false);
    setInfo('Dibatalkan.');
  };

  // Isi berubah (edit, simpan, pulihkan): ulangi agar lokasi tetap benar.
  useEffect(() => {
    if (query.current) go(true);
  }, [version]);

  return (
    <View style={styles.fill}>
      <TextInput style={styles.input} value={text} onChangeText={setText} placeholder="Teks (kosong = semua)" autoCapitalize="none" autoCorrect={false} />
      <View style={styles.row}>
        <Chip label="di Key" on={inKey} press={() => setInKey(!inKey)} />
        <Chip label="di Value" on={inValue} press={() => setInValue(!inValue)} />
      </View>
      <View style={styles.row}>
        {TYPES.map(([code, label]) => (
          <Chip key={code} label={label} on={types.includes(code)} press={() => setTypes(types.includes(code) ? types.replace(code, '') : types + code)} />
        ))}
      </View>
      <View style={styles.row}>
        <Button title="Cari" onPress={start} disabled={disabled || (!!text && !inKey && !inValue)} />
        <Button title="Batal" onPress={cancel} disabled={!running} />
        <Button title="Berikutnya" onPress={() => go(false)} disabled={disabled || !more} />
        <Button title="Edit massal" onPress={() => { cancel(); query.current = [text, inKey, inValue, types]; setBulk(true); }} disabled={disabled || locked || (!text && !types) || (!!text && !inKey && !inValue)} />
      </View>
      {bulk && (
        <Bulk
          slot={0}
          lines={lines}
          drafts={edits}
          begin={() => call(Engine.searchStart(uri, ...query.current!, drafts, ''))}
          onClose={() => { setBulk(false); go(true); }}
          onApply={(next) => { setBulk(false); onBulk(next); }}
        />
      )}
      <Text>{info}</Text>
      <FlatList
        data={hits}
        keyExtractor={(h) => String(h.chain[h.chain.length - 1].start)}
        renderItem={({ item }) => (
          <Pressable style={styles.hit} disabled={disabled} onPress={() => onPick(item.chain)}>
            <Text style={styles.path}>{path(item.chain, lines)}</Text>
            <Text numberOfLines={2}>
              {item.kind === 'o' ? '{ }' : item.kind === 'a' ? '[ ]' : item.preview + (item.truncated ? '…' : '')}
            </Text>
          </Pressable>
        )}
      />
    </View>
  );
}

const useStyles = themed((c) => ({
  fill: { flex: 1, gap: 8 },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  input: { borderWidth: 1, borderColor: c.line, borderRadius: 4, padding: 8, color: c.text },
  hit: { paddingVertical: 8, borderBottomWidth: StyleSheet.hairlineWidth, borderColor: c.line },
  path: { color: c.primary },
}));
