import { useEffect, useState } from 'react';
import { Alert, FlatList, Modal, View } from 'react-native';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { call, path, type Seg } from './engine';
import { Button, Text, themed } from './ui';

type Item = { name: string; size: number; time: number; changes: number | null; locked: boolean };
type Listing = { items: Item[]; used: number; usedAll: number };
type Change = { line: number; context: string; before: string; after: string; chain: Seg[] | null };
type Detail = { item: Item; total: number; changes: Change[] };
type Props = { uri: string; lines: boolean; onClose: () => void; onRestored: () => void };

export const size = (n: number) => (n >= 1073741824 ? `${(n / 1073741824).toFixed(2)} GB` : n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);

export default function Backups({ uri, lines, onClose, onRestored }: Props) {
  const [detail, setDetail] = useState<Detail | null>(null);
  const styles = useStyles();
  const [listing, setListing] = useState<Listing>({ items: [], used: 0, usedAll: 0 });
  const [free, setFree] = useState(0);
  const items = listing.items;
  const [info, setInfo] = useState('');
  const [busy, setBusy] = useState(false);

  const run = async (op: 'list' | 'create' | 'restore' | 'delete', name = '') => {
    setBusy(true);
    setInfo(op === 'list' ? 'Memuat…' : 'Memproses…');
    try {
      setListing(await call<Listing>(Engine.backup(uri, op, name)));
      setFree(Engine.freeSpace());
      setInfo(op === 'create' ? 'Backup dibuat dan terverifikasi.' : op === 'delete' ? 'Backup dihapus.' : '');
      if (op === 'restore') onRestored();
    } catch (e) {
      setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const open = async (item: Item) => {
    setBusy(true);
    setInfo('Membaca perubahan…');
    try {
      const r = await call<Omit<Detail, 'item'>>(Engine.backup(uri, lines ? 'detail-jsonl' : 'detail', item.name));
      setDetail({ item, ...r });
      setInfo('');
    } catch (e) {
      setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    run('list');
  }, []);

  const restore = (item: Item) =>
    Alert.alert('Pulihkan versi ini?', 'Isi file sekarang dibackup dulu, lalu diganti. Draft dibuang.', [
      { text: 'Batal', style: 'cancel' },
      { text: 'Pulihkan', onPress: () => run('restore', item.name) },
    ]);

  const remove = (item: Item) =>
    Alert.alert(
      items.length === 1 ? 'Hapus backup TERAKHIR?' : 'Hapus backup ini?',
      `${new Date(item.time).toLocaleString()} (${size(item.size)}). Tidak bisa dibatalkan.` +
        (items.length === 1 ? ' Setelah ini file ini tidak punya cadangan.' : ''),
      [
        { text: 'Batal', style: 'cancel' },
        { text: 'Hapus', style: 'destructive', onPress: () => run('delete', item.name) },
      ],
    );

  return (
    <Modal visible transparent onRequestClose={() => { if (!busy) onClose(); }}>
      <View style={styles.shade}>
        <View style={styles.dialog}>
          {detail ? (
            <>
              <Text style={styles.title}>
                {new Date(detail.item.time).toLocaleString()} · {detail.total} perubahan
                {detail.total > detail.changes.length ? ` (rincian ${detail.changes.length} pertama)` : ''}
              </Text>
              <FlatList
                data={detail.changes}
                keyExtractor={(_, i) => String(i)}
                renderItem={({ item }) => (
                  <View style={styles.change}>
                    <Text style={styles.dim}>
                      {item.chain ? path(item.chain, lines) : `baris ${item.line}: ${item.context}…`}
                    </Text>
                    <Text style={styles.before}>− {item.before || '(kosong)'}</Text>
                    <Text style={styles.after}>+ {item.after || '(dihapus)'}</Text>
                  </View>
                )}
              />
              <View style={styles.row}>
                <Button title="Kembali" onPress={() => setDetail(null)} />
                <Button title="Pulihkan versi sebelumnya" disabled={busy} onPress={() => restore(detail.item)} />
              </View>
            </>
          ) : (
            <>
          <Text style={styles.title}>Riwayat dan backup ({items.length})</Text>
          <Text style={styles.dim}>
            File ini: {size(listing.used)} · Semua file: {size(listing.usedAll)} · Ruang kosong: {size(free)}
          </Text>
          {!!info && <Text>{info}</Text>}
          <FlatList
            data={items}
            keyExtractor={(b) => b.name}
            renderItem={({ item }) => (
              <View style={styles.entry}>
                <View style={styles.full}>
                  <Text>{new Date(item.time).toLocaleString()}</Text>
                  <Text style={styles.dim}>
                    {size(item.size)} · {item.changes === null ? 'backup' : `sebelum ${item.changes} perubahan`}
                  </Text>
                </View>
                {item.changes !== null && <Button title="Lihat" disabled={busy} onPress={() => open(item)} />}
                <Button title="Pulihkan" disabled={busy} onPress={() => restore(item)} />
                <Button title={item.locked ? 'Dipakai' : 'Hapus'} disabled={busy || item.locked} onPress={() => remove(item)} />
              </View>
            )}
          />
          <View style={styles.row}>
            <Button title="Buat backup" disabled={busy} onPress={() => run('create')} />
            <Button title="Tutup" disabled={busy} onPress={onClose} />
          </View>
            </>
          )}
        </View>
      </View>
    </Modal>
  );
}

const useStyles = themed((c) => ({
  shade: { flex: 1, justifyContent: 'center', padding: 16, backgroundColor: c.shade },
  dialog: { backgroundColor: c.surface, padding: 16, gap: 12, borderRadius: 24, maxHeight: '85%' },
  title: { fontWeight: 'bold' },
  row: { flexDirection: 'row', gap: 12, alignItems: 'center', paddingVertical: 6 },
  entry: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, paddingVertical: 8, borderBottomWidth: 1, borderColor: c.line },
  full: { width: '100%' },
  dim: { color: c.dim },
  change: { paddingVertical: 6, borderBottomWidth: 1, borderColor: c.line },
  before: { color: c.draft },
  after: { color: c.str },
}));
