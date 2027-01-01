import { useEffect, useRef, useState } from 'react';
import { FlatList, Pressable, ScrollView, View, StyleSheet } from 'react-native';
import { Button, Text, themed, Chip } from './ui';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { call, path, type Seg } from './engine';
import { buildTable, type Item, type Row } from './table';

const ROWS = 50;
const MEMBERS = 200;
const MAX_MEMBERS = 600;
const WIDTHS = [90, 140, 240];

type Kids = { items: Item[]; more: boolean };
type Props = {
  uri: string;
  lines: boolean;
  /** Jalur ke object/array; kosong = daftar record JSONL; null = belum dipilih. */
  target: Seg[] | null;
  edits: Record<number, { value: string }>;
  reload: number;
  disabled: boolean;
  onEdit: (item: Item) => void;
  onPick: (chain: Seg[]) => void;
};

const children = (uri: string, parent: number, offset: number, limit: number) =>
  call<Kids>(Engine.children(uri, parent, offset, limit));

export default function Table({ uri, lines, target, edits, reload, disabled, onEdit, onPick }: Props) {
  const styles = useStyles();
  const [rows, setRows] = useState<Row[]>([]);
  const [chain, setChain] = useState<Seg[]>([]);
  const [offset, setOffset] = useState(0);
  const [more, setMore] = useState(false);
  const [hidden, setHidden] = useState<string[]>([]);
  const [width, setWidth] = useState(1);
  const [info, setInfo] = useState('');
  const run = useRef(0);

  const load = async (at: number) => {
    if (!target) return;
    const id = ++run.current;
    setInfo('Memuat…');
    try {
      // Posisi byte bisa bergeser setelah simpan, jadi telusuri ulang lewat urutan.
      let parent = -1;
      const now: Seg[] = [];
      for (const seg of target) {
        const found = (await children(uri, parent, seg.index, 1)).items[0];
        if (!found) throw new Error('Struktur berubah; pilih ulang dari Pohon.');
        parent = found.start;
        now.push({ ...seg, start: found.start });
      }
      const page = await children(uri, parent, at, ROWS);
      const next: Row[] = [];
      for (const [n, item] of page.items.entries()) {
        let members: Item[] = [];
        let cut = false;
        if (item.kind === 'o' || item.kind === 'a') {
          do {
            const kids = await children(uri, item.start, members.length, MEMBERS);
            members = members.concat(kids.items);
            cut = kids.more;
          } while (cut && members.length < MAX_MEMBERS);
        }
        if (id !== run.current) return;
        next.push({ item, index: at + n, members, cut });
      }
      setChain(now);
      setRows(next);
      setOffset(at);
      setMore(page.more);
      setInfo(next.length ? `Baris ${at + 1}–${at + next.length}` : 'Kosong.');
    } catch (e) {
      if (id === run.current) {
        setRows([]);
        setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
      }
    }
  };

  const key = target?.map((s) => s.index).join('/');
  useEffect(() => {
    setHidden([]);
    load(0);
  }, [key]);
  useEffect(() => {
    load(offset);
  }, [reload]);

  if (!target) return <Text>Tekan lama sebuah object atau array di Pohon untuk membukanya sebagai tabel.</Text>;

  const { columns, cells } = buildTable(rows);
  const shown = columns.filter((c) => !hidden.includes(c));
  const size = { width: WIDTHS[width] };
  const location = chain.length ? path(chain, lines) : 'semua record';

  return (
    <View style={styles.fill}>
      <Text style={styles.link}>{location}</Text>
      <View style={styles.bar}>
        <Button title="‹" onPress={() => load(offset - ROWS)} disabled={disabled || offset === 0} />
        <Button title="›" onPress={() => load(offset + ROWS)} disabled={disabled || !more} />
        {['Sempit', 'Sedang', 'Lebar'].map((label, i) => (
          <Chip key={label} label={label} on={width === i} press={() => setWidth(i)} />
        ))}
      </View>
      <Text>
        {info} · {shown.length}/{columns.length} kolom
      </Text>
      <ScrollView horizontal style={styles.columns} contentContainerStyle={styles.bar}>
        {columns.map((c) => (
          <Chip key={c} label={c || '""'} on={!hidden.includes(c)} press={() => setHidden(hidden.includes(c) ? hidden.filter((h) => h !== c) : [...hidden, c])} />
        ))}
      </ScrollView>
      <ScrollView horizontal>
        <View>
          <View style={styles.row}>
            <Text style={[styles.cell, styles.number, styles.head]}>#</Text>
            {shown.map((c) => (
              <Text key={c} numberOfLines={1} style={[styles.cell, size, styles.head]}>{c}</Text>
            ))}
          </View>
          <FlatList
            data={rows}
            extraData={[edits, hidden, width]}
            keyExtractor={(r) => String(r.item.start)}
            renderItem={({ item: row, index: n }) => {
              const seg: Seg = { start: row.item.start, index: row.index, key: row.item.key };
              return (
                <View style={styles.row}>
                  <Text style={[styles.cell, styles.number, styles.link]} onPress={() => !disabled && onPick([...chain, seg])}>
                    {row.index + 1}
                    {row.cut ? ' …' : ''}
                  </Text>
                  {shown.map((column) => {
                    const item = cells[n].get(column);
                    if (!item) return <Text key={column} style={[styles.cell, size, styles.empty]}>—</Text>;
                    const box = item.kind === 'o' || item.kind === 'a';
                    const draft = edits[item.start];
                    const press = () => {
                      if (!box) return onEdit(item);
                      const index = row.members.indexOf(item);
                      onPick([...chain, seg, { start: item.start, index, key: item.key }]);
                    };
                    return (
                      <Pressable key={column} disabled={disabled} onPress={press} style={[styles.cell, size]}>
                        <Text numberOfLines={3} style={draft && styles.draft}>
                          {box
                            ? item.kind === 'o' ? '{ } ↗' : '[ ] ↗'
                            : item.kind === 'x' ? 'record rusak' : (draft?.value ?? item.preview) + (item.truncated ? '…' : '')}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
              );
            }}
          />
        </View>
      </ScrollView>
    </View>
  );
}

const useStyles = themed((c) => ({
  fill: { flex: 1, gap: 8 },
  bar: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, alignItems: 'center' },
  columns: { flexGrow: 0 },
  row: { flexDirection: 'row', borderBottomWidth: StyleSheet.hairlineWidth, borderColor: c.line },
  cell: { padding: 8, borderRightWidth: StyleSheet.hairlineWidth, borderColor: c.line },
  number: { width: 64 },
  head: { fontWeight: 'bold', backgroundColor: c.surface },
  empty: { color: c.dim },
  draft: { color: c.draft },
  link: { color: c.primary },
}));
