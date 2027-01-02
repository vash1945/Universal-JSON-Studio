import { useEffect, useRef, useState } from 'react';
import { FlatList, Modal, View } from 'react-native';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { holdAutoSave } from './autosave';
import { MAX_TARGETS, plan, tooMany, type Operation, type Target } from './bulk';
import type { Drafts } from './drafts';
import Editor from './Editor';
import { call, path, type Seg } from './engine';
import { Button, Chip, Text, TextInput, themed } from './ui';

type Hit = { kind: string; original: string; truncated: boolean; end: number; chain: Seg[] };
type Props = {
  /** Mulai sesi pencarian di `slot`; hasilnya menjadi sasaran. */
  begin: () => Promise<unknown>;
  slot: number;
  lines: boolean;
  drafts: Drafts;
  onApply: (next: Drafts) => void;
  onClose: () => void;
};

export default function Bulk({ begin, slot, lines, drafts, onApply, onClose }: Props) {
  const styles = useStyles();
  const [targets, setTargets] = useState<(Target & { path: string })[] | null>(null);
  const [info, setInfo] = useState('Mengumpulkan sasaran…');
  const [replace, setReplace] = useState(false);
  const [find, setFind] = useState('');
  const [replacement, setReplacement] = useState('');
  const [value, setValue] = useState('null');
  const [editing, setEditing] = useState(false);
  const alive = useRef(true);

  useEffect(() => holdAutoSave(), []);

  useEffect(() => {
    alive.current = true;
    (async () => {
      try {
        await begin();
        const found: (Target & { path: string })[] = [];
        let done = false;
        while (!done && alive.current) {
          const r = await call<{ hits: Hit[]; done: boolean }>(Engine.searchStep(slot, 500));
          // Object/array tidak ikut diubah massal.
          for (const h of r.hits) {
            if (h.kind === 'o' || h.kind === 'a') continue;
            found.push({ start: h.chain[h.chain.length - 1].start, end: h.end, original: h.original, truncated: h.truncated, path: path(h.chain, lines) });
          }
          if (tooMany(found.length)) {
            return setInfo(`Ditolak: lebih dari ${MAX_TARGETS} sasaran, tidak ada yang diubah. Persempit pencarian atau pilih key lain.`);
          }
          done = r.done;
        }
        if (!alive.current) return;
        setTargets(found);
        setInfo('');
      } catch (e) {
        setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
      }
    })();
    return () => {
      alive.current = false;
    };
  }, []);

  const op: Operation = replace ? { kind: 'replace', find, replacement } : { kind: 'set', value };
  const result = targets ? plan(targets, drafts, op) : null;
  const paths = new Map(targets?.map((t) => [t.start, t.path]));

  return (
    <Modal visible transparent onRequestClose={onClose}>
      <View style={styles.shade}>
        <View style={styles.dialog}>
          <Text style={styles.title}>Edit massal</Text>
          {!!info && <Text>{info}</Text>}
          <View style={styles.row}>
            <Chip label="Isi dengan nilai" on={!replace} press={() => setReplace(false)} />
            <Chip label="Ganti teks" on={replace} press={() => setReplace(true)} />
          </View>
          {replace ? (
            <>
              <TextInput style={styles.input} placeholder="Cari (huruf besar dibedakan)" autoCapitalize="none" value={find} onChangeText={setFind} />
              <TextInput style={styles.input} placeholder="Ganti dengan" autoCapitalize="none" value={replacement} onChangeText={setReplacement} />
            </>
          ) : (
            <View style={styles.row}>
              <Text>Nilai baru: {value}</Text>
              <Button title="Ubah" onPress={() => setEditing(true)} />
            </View>
          )}
          {result && (
            <Text>
              {result.changes.length} dari {targets!.length} nilai akan berubah
              {result.skipped ? `, ${result.skipped} teks terlalu panjang dilewati` : ''}
            </Text>
          )}
          <FlatList
            data={result?.changes ?? []}
            keyExtractor={(c) => String(c.start)}
            renderItem={({ item }) => (
              <View style={styles.item}>
                <Text style={styles.dim}>{paths.get(item.start)}</Text>
                <Text numberOfLines={3}>
                  {item.before} → {item.after}
                </Text>
              </View>
            )}
          />
          <View style={styles.row}>
            <Button title="Batal" onPress={onClose} />
            <Button title="Terapkan ke draft" disabled={!result?.changes.length} onPress={() => result && onApply(result.next)} />
          </View>
        </View>
      </View>
      {editing && (
        <Editor
          raw={value}
          onCancel={() => setEditing(false)}
          onApply={(v) => {
            setValue(v);
            setEditing(false);
          }}
        />
      )}
    </Modal>
  );
}

const useStyles = themed((c) => ({
  shade: { flex: 1, justifyContent: 'center', padding: 12, backgroundColor: c.shade },
  dialog: { backgroundColor: c.surface, padding: 16, gap: 10, borderRadius: 24, height: '90%' },
  title: { fontWeight: 'bold' },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, alignItems: 'center' },
  input: { borderWidth: 1, borderColor: c.line, borderRadius: 4, padding: 8 },
  item: { paddingVertical: 6, borderBottomWidth: 1, borderColor: c.line },
  dim: { color: c.dim },
}));
