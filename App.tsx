import { useState } from 'react';
import { Alert, Button, FlatList, Modal, Pressable, StyleSheet, Text, TextInput, View } from 'react-native';
import Engine from './modules/ujs-engine/src/UjsEngineModule';

const PAGE = 100;
const ROOT = -1;

type Item = { key: string | null; start: number; end: number; kind: string; preview: string; truncated: boolean };
type Kids = { items: Item[]; more: boolean };
type Doc = { uri: string; name: string; lines: boolean; tree: boolean };
type Row =
  | { id: string; depth: number; item: Item; label: string }
  | { id: string; depth: number; more: number };

async function call<T>(promise: Promise<string>): Promise<T> {
  const r = JSON.parse(await promise);
  if (r.failure) throw new Error(r.failure);
  return r as T;
}

const isBox = (i: Item) => i.kind === 'o' || i.kind === 'a';

function keyText(raw: string) {
  try {
    return JSON.parse(raw) as string;
  } catch {
    return raw;
  }
}

export default function App() {
  const [doc, setDoc] = useState<Doc | null>(null);
  const [kids, setKids] = useState<Record<number, Kids>>({});
  const [drafts, setDrafts] = useState<Record<number, { end: number; value: string }>>({});
  const [editing, setEditing] = useState<{ item: Item; value: string } | null>(null);
  const [status, setStatus] = useState('Buka file untuk mulai.');
  const [busy, setBusy] = useState(false);
  const dirty = Object.keys(drafts).length;

  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    try {
      await task();
    } catch (e) {
      setStatus(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const confirm = (title: string, text: string, ok: () => void) =>
    Alert.alert(title, text, [{ text: 'Batal', style: 'cancel' }, { text: 'Ya', onPress: ok }]);

  const load = async (uri: string, parent: number, offset: number) => {
    const page = await call<Kids>(Engine.children(uri, parent, offset, PAGE));
    setKids((k) => ({
      ...k,
      [parent]: { more: page.more, items: offset ? [...(k[parent]?.items ?? []), ...page.items] : page.items },
    }));
  };

  const openDoc = async (uri: string, name: string) => {
    const lines = name.toLowerCase().endsWith('.jsonl');
    if (!lines && !name.toLowerCase().endsWith('.json')) throw new Error('Pilih file .json atau .jsonl');
    setKids({});
    setDrafts({});
    setDoc(null);
    const r = await call<{ tree: boolean; errorCount: number; error: string | null; pending: boolean }>(
      Engine.open(uri, lines),
    );
    setDoc({ uri, name, lines, tree: r.tree });
    setStatus(
      (r.pending ? 'PENYIMPANAN TERAKHIR TERPUTUS. Tekan Pulihkan.\n' : '') +
        (r.errorCount ? `${r.errorCount} error, pertama: ${r.error}` : `${name}: valid`),
    );
    if (r.tree) await load(uri, ROOT, 0);
  };

  const pick = () => {
    const go = () =>
      run(async () => {
        const f = await Engine.pick();
        if (f) await openDoc(f.uri, f.name);
      });
    if (dirty) confirm('Buang draft?', `${dirty} perubahan belum disimpan.`, go);
    else go();
  };

  const save = () =>
    confirm('Simpan ke file asli?', `${dirty} nilai diubah. Backup dibuat dulu.`, () =>
      run(async () => {
        if (!doc) return;
        const patches = Object.entries(drafts).map(([start, d]) => `${start} ${d.end} ${d.value}`);
        const r = await call<{ unchanged: number }>(Engine.save(doc.uri, patches.join('\n')));
        await openDoc(doc.uri, doc.name);
        setStatus(`Tersimpan. ${r.unchanged} byte tak diedit terverifikasi identik. Backup dibuat.`);
      }),
    );

  const restore = () =>
    confirm('Pulihkan backup terakhir?', 'Isi file sekarang akan diganti.', () =>
      run(async () => {
        if (!doc) return;
        await call(Engine.restore(doc.uri));
        await openDoc(doc.uri, doc.name);
        setStatus('Backup dipulihkan dan terverifikasi.');
      }),
    );

  const press = (item: Item) => {
    if (busy || !doc) return;
    if (isBox(item)) {
      if (kids[item.start]) {
        setKids((k) => {
          const next = { ...k };
          delete next[item.start];
          return next;
        });
      } else run(() => load(doc.uri, item.start, 0));
    } else if (item.kind === 'x' || item.truncated) {
      setStatus(item.kind === 'x' ? 'Record rusak: belum bisa diedit.' : 'Nilai terlalu panjang untuk diedit di versi ini.');
    } else {
      setEditing({ item, value: drafts[item.start]?.value ?? item.preview });
    }
  };

  const apply = () => {
    if (!editing) return;
    const { item } = editing;
    const value = editing.value.trim();
    try {
      // Hanya untuk validasi; teks yang diketik disimpan apa adanya.
      const parsed = JSON.parse(value);
      if ((parsed !== null && typeof parsed === 'object') || /[\r\n]/.test(value)) throw new Error();
    } catch {
      Alert.alert('Tidak valid', 'Isi satu nilai JSON: "teks", angka, true, false, atau null.');
      return;
    }
    setDrafts((d) => {
      const next = { ...d };
      if (value === item.preview) delete next[item.start];
      else next[item.start] = { end: item.end, value };
      return next;
    });
    setEditing(null);
  };

  const rows: Row[] = [];
  const walk = (parent: number, depth: number) => {
    const node = kids[parent];
    if (!node) return;
    node.items.forEach((item, i) => {
      const label = item.key !== null ? keyText(item.key) : parent === ROOT && !doc?.lines ? 'root' : `[${i}]`;
      rows.push({ id: `${item.start}`, depth, item, label });
      walk(item.start, depth + 1);
    });
    if (node.more) rows.push({ id: `more${parent}`, depth, more: parent });
  };
  walk(ROOT, 0);

  return (
    <View style={styles.screen}>
      <View style={styles.bar}>
        <Button title="Buka" onPress={pick} disabled={busy} />
        <Button title={`Simpan (${dirty})`} onPress={save} disabled={busy || !dirty} />
        <Button title="Pulihkan" onPress={restore} disabled={busy || !doc} />
        <Button title="Uji 7" onPress={() => run(async () => setStatus(await Engine.selfTest()))} disabled={busy} />
      </View>
      <Text selectable>{busy ? 'Memproses…' : status}</Text>
      <Text style={styles.dim}>Baris dimuat: {rows.length}</Text>
      <FlatList
        data={rows}
        keyExtractor={(r) => r.id}
        renderItem={({ item: row }) => {
          const indent = { paddingLeft: Math.min(row.depth, 12) * 14 };
          if ('more' in row) {
            return (
              <Pressable style={[styles.row, indent]} disabled={busy} onPress={() => doc && run(() => load(doc.uri, row.more, kids[row.more].items.length))}>
                <Text style={styles.link}>Muat {PAGE} lagi…</Text>
              </Pressable>
            );
          }
          const { item, label } = row;
          const draft = drafts[item.start];
          const value = isBox(item)
            ? `${kids[item.start] ? '▼' : '▶'} ${item.kind === 'o' ? '{ }' : '[ ]'}`
            : item.kind === 'x'
              ? 'record rusak'
              : (draft?.value ?? item.preview) + (item.truncated ? '…' : '');
          return (
            <Pressable style={[styles.row, indent]} onPress={() => press(item)}>
              <Text numberOfLines={2} style={draft && styles.draft}>
                {label}: {value}
              </Text>
            </Pressable>
          );
        }}
      />
      <Modal visible={!!editing} transparent onRequestClose={() => setEditing(null)}>
        <View style={styles.shade}>
          <View style={styles.dialog}>
            <Text>Nilai JSON (teks pakai tanda kutip)</Text>
            <TextInput
              style={styles.input}
              multiline
              autoFocus
              autoCapitalize="none"
              autoCorrect={false}
              value={editing?.value ?? ''}
              onChangeText={(value) => setEditing((e) => e && { ...e, value })}
            />
            <View style={styles.bar}>
              <Button title="Batal" onPress={() => setEditing(null)} />
              <Button title="Terapkan" onPress={apply} />
            </View>
          </View>
        </View>
      </Modal>
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, padding: 12, paddingTop: 48, paddingBottom: 32, gap: 8, backgroundColor: '#fff' },
  bar: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, justifyContent: 'space-between' },
  dim: { color: '#666' },
  row: { paddingVertical: 10, borderBottomWidth: StyleSheet.hairlineWidth, borderColor: '#ddd' },
  link: { color: '#1565c0' },
  draft: { color: '#c65100' },
  shade: { flex: 1, justifyContent: 'center', padding: 24, backgroundColor: '#0008' },
  dialog: { backgroundColor: '#fff', padding: 16, gap: 12, borderRadius: 8 },
  input: { borderWidth: 1, borderColor: '#999', padding: 8, maxHeight: 200, color: '#000' },
});
