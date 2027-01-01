import { useEffect, useRef, useState } from 'react';
import { Alert, BackHandler, StatusBar, useColorScheme, FlatList, Pressable, View, StyleSheet } from 'react-native';
import { Button, Text, TextInput, themed, ThemeContext, light, dark } from './ui';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import Collect from './Collect';
import Editor from './Editor';
import RawView from './Raw';
import Search from './Search';
import Table from './Table';
import { call, keyText, type Seg } from './engine';

const PAGE = 100;
const ROOT = -1;

type Item = { key: string | null; start: number; end: number; kind: string; preview: string; truncated: boolean };
type Kids = { items: Item[]; more: boolean; from: number };
type Doc = { uri: string; name: string; lines: boolean; tree: boolean };
type Row =
  | { id: string; depth: number; item: Item; label: string; chain: Seg[] }
  | { id: string; depth: number; more: number }
  | { id: string; depth: number; prev: number };

const isBox = (i: Item) => i.kind === 'o' || i.kind === 'a';

const MODES = ['system', 'light', 'dark'] as const;
type Mode = (typeof MODES)[number];
const MODE_LABEL: Record<Mode, string> = { system: 'Sistem', light: 'Terang', dark: 'Gelap' };

export default function App() {
  const system = useColorScheme();
  const [mode, setMode] = useState<Mode>(() => {
    const saved = Engine.getTheme() as Mode;
    return MODES.includes(saved) ? saved : 'system';
  });
  const isDark = mode === 'system' ? system === 'dark' : mode === 'dark';
  const colors = isDark ? dark : light;
  const cycleTheme = () => {
    const next = MODES[(MODES.indexOf(mode) + 1) % MODES.length];
    Engine.setTheme(next);
    setMode(next);
  };

  return (
    <ThemeContext.Provider value={colors}>
      <StatusBar barStyle={isDark ? 'light-content' : 'dark-content'} />
      <Main themeLabel={MODE_LABEL[mode]} onTheme={cycleTheme} />
    </ThemeContext.Provider>
  );
}

function Main({ themeLabel, onTheme }: { themeLabel: string; onTheme: () => void }) {
  const styles = useStyles();
  const [doc, setDoc] = useState<Doc | null>(null);
  const [kids, setKids] = useState<Record<number, Kids>>({});
  const [drafts, setDrafts] = useState<Record<number, { end: number; value: string }>>({});
  const [editing, setEditing] = useState<{ item: Item; value: string } | null>(null);
  const [status, setStatus] = useState('Buka file untuk mulai.');
  const [busy, setBusy] = useState(false);
  const [tab, setTab] = useState<'tree' | 'search' | 'collect' | 'table' | 'raw'>('tree');
  // Naik setiap isi berubah, agar hasil pencarian dihitung ulang.
  const [version, setVersion] = useState(0);
  // Naik hanya saat file dibaca ulang (buka, simpan, pulihkan).
  const [reload, setReload] = useState(0);
  const [focus, setFocus] = useState<number | null>(null);
  const list = useRef<FlatList<Row>>(null);
  const [table, setTable] = useState<Seg[] | null>(null);
  const [rawDirty, setRawDirty] = useState(false);
  const dirty = Object.keys(drafts).length;

  // Tombol kembali Android: jangan buang draft tanpa bertanya.
  useEffect(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      if (editing) setEditing(null);
      else if (tab !== 'tree' && doc?.tree) setTab('tree');
      else if (dirty || rawDirty) confirm('Keluar dan buang draft?', 'Ada perubahan yang belum disimpan.', () => BackHandler.exitApp());
      else return false;
      return true;
    });
    return () => sub.remove();
  });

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

  const fetchPage = (uri: string, parent: number, offset: number) =>
    call<Omit<Kids, 'from'>>(Engine.children(uri, parent, offset, PAGE));

  const load = async (uri: string, parent: number, offset: number) => {
    const page = await fetchPage(uri, parent, offset);
    setKids((k) => {
      const old = k[parent];
      const next: Kids = !old
        ? { ...page, from: offset }
        : offset < old.from
          ? { ...old, from: offset, items: [...page.items, ...old.items] }
          : { ...old, more: page.more, items: [...old.items, ...page.items] };
      return { ...k, [parent]: next };
    });
  };

  // Buka jalur menuju hasil pencarian, hanya memuat halaman yang dilalui.
  const reveal = (chain: Seg[]) =>
    run(async () => {
      if (!doc) return;
      const next = { ...kids };
      let parent = ROOT;
      for (const seg of chain) {
        const node = next[parent];
        if (!node || seg.index < node.from || seg.index >= node.from + node.items.length) {
          const from = Math.floor(seg.index / PAGE) * PAGE;
          next[parent] = { ...(await fetchPage(doc.uri, parent, from)), from };
        }
        parent = seg.start;
      }
      setKids(next);
      setFocus(chain[chain.length - 1].start);
      setTab('tree');
    });

  const openDoc = async (uri: string, name: string) => {
    const lines = name.toLowerCase().endsWith('.jsonl');
    if (!lines && !name.toLowerCase().endsWith('.json')) throw new Error('Pilih file .json atau .jsonl');
    setKids({});
    setDrafts({});
    setRawDirty(false);
    // File yang sama: Search tetap terpasang agar kuerinya bisa diulang.
    if (uri !== doc?.uri) {
      setDoc(null);
      setTable(lines ? [] : null);
      setTab('tree');
    }
    const r = await call<{ tree: boolean; errorCount: number; error: string | null; pending: boolean }>(
      Engine.open(uri, lines),
    );
    setDoc({ uri, name, lines, tree: r.tree });
    setStatus(
      (r.pending ? 'PENYIMPANAN TERAKHIR TERPUTUS. Tekan Pulihkan.\n' : '') +
        (r.errorCount ? `${r.errorCount} error, pertama: ${r.error}` : `${name}: valid`),
    );
    if (r.tree) await load(uri, ROOT, 0);
    // .json rusak: hanya Raw yang bisa dibuka (untuk diperbaiki).
    else setTab('raw');
    setFocus(null);
    setVersion((v) => v + 1);
    setReload((v) => v + 1);
  };

  const pick = () => {
    const go = () =>
      run(async () => {
        const f = await Engine.pick();
        if (f) await openDoc(f.uri, f.name);
      });
    if (dirty || rawDirty) confirm('Buang draft?', 'Ada perubahan yang belum disimpan.', go);
    else go();
  };

  const save = () =>
    confirm('Simpan ke file asli?', `${dirty} nilai diubah. Backup dibuat dulu.`, () =>
      run(async () => {
        if (!doc) return;
        const r = await call<{ unchanged: number }>(Engine.save(doc.uri, patches));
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
    if (!isBox(item) && rawDirty) {
      setStatus('Ada draft Raw. Simpan atau buang dulu di tab Raw.');
      return;
    }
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

  const apply = (item: Item, value: string) => {
    setDrafts((d) => {
      const next = { ...d };
      if (value === item.preview) delete next[item.start];
      else next[item.start] = { end: item.end, value };
      return next;
    });
    setEditing(null);
    setVersion((v) => v + 1);
  };

  const rows: Row[] = [];
  const walk = (parent: number, depth: number, above: Seg[]) => {
    const node = kids[parent];
    if (!node) return;
    if (node.from > 0) rows.push({ id: `prev${parent}`, depth, prev: parent });
    node.items.forEach((item, n) => {
      const i = node.from + n;
      const label = item.key !== null ? keyText(item.key) : parent === ROOT && !doc?.lines ? 'root' : `[${i}]`;
      const chain = [...above, { start: item.start, index: i, key: item.key }];
      rows.push({ id: `${item.start}`, depth, item, label, chain });
      walk(item.start, depth + 1, chain);
    });
    if (node.more) rows.push({ id: `more${parent}`, depth, more: parent });
  };
  walk(ROOT, 0, []);
  const patches = Object.entries(drafts)
    .map(([start, d]) => `${start} ${d.end} ${d.value}`)
    .join('\n');

  useEffect(() => {
    if (focus === null || tab !== 'tree') return;
    const index = rows.findIndex((r) => 'item' in r && r.item.start === focus);
    if (index >= 0) setTimeout(() => list.current?.scrollToIndex({ index, viewPosition: 0.3 }), 100);
  }, [focus, tab]);

  return (
    <View style={styles.screen}>
      <View style={styles.bar}>
        <Button title="Buka" onPress={pick} disabled={busy} />
        <Button title={`Simpan (${dirty})`} onPress={save} disabled={busy || !dirty || rawDirty} />
        <Button title="Pulihkan" onPress={restore} disabled={busy || !doc} />
        <Button title={themeLabel} onPress={onTheme} />
        <Button title="Uji" onPress={() => run(async () => setStatus(await Engine.selfTest()))} disabled={busy} />
      </View>
      <View style={styles.bar}>
        <Button title="Pohon" onPress={() => setTab('tree')} disabled={tab === 'tree'} />
        <Button title="Cari" onPress={() => setTab('search')} disabled={tab === 'search' || !doc?.tree} />
        <Button title="Koleksi" onPress={() => setTab('collect')} disabled={tab === 'collect' || !doc?.tree} />
        <Button title="Tabel" onPress={() => setTab('table')} disabled={tab === 'table' || !doc?.tree} />
        <Button title="Raw" onPress={() => setTab('raw')} disabled={tab === 'raw' || !doc} />
      </View>
      <Text selectable>{busy ? 'Memproses…' : status}</Text>
      <View style={[styles.fill, tab !== 'search' && styles.hidden]}>
        {doc?.tree && (
          <Search key={doc.uri} uri={doc.uri} lines={doc.lines} drafts={patches} version={version} disabled={busy} onPick={reveal} />
        )}
      </View>
      <View style={[styles.fill, tab !== 'collect' && styles.hidden]}>
        {doc?.tree && (
          <Collect key={doc.uri} uri={doc.uri} lines={doc.lines} edits={drafts} patches={patches} reload={reload} disabled={busy} onEdit={press} onPick={reveal} />
        )}
      </View>
      <View style={[styles.fill, tab !== 'table' && styles.hidden]}>
        {doc?.tree && (
          <Table key={doc.uri} uri={doc.uri} lines={doc.lines} target={table} edits={drafts} reload={reload} disabled={busy} onEdit={press} onPick={reveal} />
        )}
      </View>
      <View style={[styles.fill, tab !== 'raw' && styles.hidden]}>
        {doc && (
          <RawView
            key={doc.uri}
            uri={doc.uri}
            lines={doc.lines}
            active={tab === 'raw'}
            locked={dirty > 0}
            reload={reload}
            disabled={busy}
            onDirty={setRawDirty}
            onSaved={(message) =>
              run(async () => {
                await openDoc(doc.uri, doc.name);
                setStatus(message);
              })
            }
          />
        )}
      </View>
      <Text style={[styles.dim, tab !== 'tree' && styles.hidden]}>Baris dimuat: {rows.length}</Text>
      <FlatList
        ref={list}
        style={tab !== 'tree' && styles.hidden}
        onScrollToIndexFailed={({ index, averageItemLength }) => {
          list.current?.scrollToOffset({ offset: index * averageItemLength, animated: false });
          setTimeout(() => list.current?.scrollToIndex({ index, viewPosition: 0.3 }), 200);
        }}
        data={rows}
        keyExtractor={(r) => r.id}
        renderItem={({ item: row }) => {
          const indent = { paddingLeft: Math.min(row.depth, 12) * 14 };
          if ('prev' in row) {
            const from = kids[row.prev].from;
            return (
              <Pressable style={[styles.row, indent]} disabled={busy} onPress={() => doc && run(() => load(doc.uri, row.prev, from - PAGE))}>
                <Text style={styles.link}>Muat {PAGE} sebelumnya…</Text>
              </Pressable>
            );
          }
          if ('more' in row) {
            return (
              <Pressable style={[styles.row, indent]} disabled={busy} onPress={() => doc && run(() => load(doc.uri, row.more, kids[row.more].from + kids[row.more].items.length))}>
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
            <Pressable style={[styles.row, indent, item.start === focus && styles.focus]} onPress={() => press(item)}
              onLongPress={() => {
                if (!isBox(item) || busy) return;
                setTable(row.chain);
                setTab('table');
              }}>
              <Text numberOfLines={2} style={draft && styles.draft}>
                {label}: {value}
              </Text>
            </Pressable>
          );
        }}
      />
      {editing && (
        <Editor raw={editing.value} onCancel={() => setEditing(null)} onApply={(value) => apply(editing.item, value)} />
      )}
    </View>
  );
}

const useStyles = themed((c) => ({
  screen: { flex: 1, padding: 12, paddingTop: 48, paddingBottom: 32, gap: 8, backgroundColor: c.bg },
  bar: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, justifyContent: 'space-between' },
  dim: { color: c.dim },
  fill: { flex: 1 },
  hidden: { display: 'none' },
  focus: { backgroundColor: c.mark },
  row: { paddingVertical: 10, borderBottomWidth: StyleSheet.hairlineWidth, borderColor: c.line },
  link: { color: c.primary },
  draft: { color: c.draft },
}));
