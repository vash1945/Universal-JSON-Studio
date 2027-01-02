import { useEffect, useState } from 'react';
import { Alert, FlatList, Modal, View } from 'react-native';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { size } from './Backups';
import { call } from './engine';
import { Button, Text, themed } from './ui';

type Item = {
  id: string; name: string; size: number; time: number; locked: boolean;
  source: string; location: string; status: string;
};
type Listing = { items: Item[]; usedAll: number };

/** Backup semua file, termasuk yang sumbernya sudah tidak ada. Hapus hanya satuan. */
export default function AllBackups({ onClose }: { onClose: () => void }) {
  const styles = useStyles();
  const [listing, setListing] = useState<Listing>({ items: [], usedAll: 0 });
  const [free, setFree] = useState(0);
  const [info, setInfo] = useState('');
  const [busy, setBusy] = useState(false);
  const { items } = listing;

  const run = async (target?: Item) => {
    setBusy(true);
    setInfo(target ? 'Menghapus…' : 'Memuat…');
    try {
      setListing(await call<Listing>(Engine.library(target?.id ?? '', target?.name ?? '')));
      setFree(Engine.freeSpace());
      setInfo(target ? 'Satu backup dihapus.' : '');
    } catch (e) {
      setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    run();
  }, []);

  const remove = (item: Item) => {
    const last = items.filter((i) => i.id === item.id).length === 1;
    Alert.alert(
      last ? 'Hapus backup TERAKHIR file ini?' : 'Hapus backup ini?',
      `${item.source || 'Sumber tidak diketahui'}\n${new Date(item.time).toLocaleString()} (${size(item.size)})\n` +
        `Status sumber: ${item.status}.` +
        (last ? '\nSetelah ini tidak ada cadangan lagi untuk file tersebut.' : ''),
      [
        { text: 'Batal', style: 'cancel' },
        { text: 'Hapus', style: 'destructive', onPress: () => run(item) },
      ],
    );
  };

  const backupBytes = items.reduce((n, i) => n + i.size, 0);

  return (
    <Modal visible transparent onRequestClose={() => { if (!busy) onClose(); }}>
      <View style={styles.shade}>
        <View style={styles.dialog}>
          <Text style={styles.title}>Semua Backup ({items.length})</Text>
          <Text style={styles.dim}>
            Terpakai: {size(listing.usedAll)} (backup {size(backupBytes)}, lainnya {size(Math.max(0, listing.usedAll - backupBytes))}) · Kosong: {size(free)}
          </Text>
          {!!info && <Text>{info}</Text>}
          <FlatList
            data={items}
            keyExtractor={(i) => `${i.id}/${i.name}`}
            renderItem={({ item }) => (
              <View style={styles.entry}>
                <Text style={styles.title}>{item.source || '(nama tidak tercatat)'}</Text>
                <Text style={styles.dim}>{item.location || `folder ${item.id}`}</Text>
                <Text>
                  {new Date(item.time).toLocaleString()} · {size(item.size)}
                </Text>
                <Text style={item.status !== 'Ada' && styles.warn}>Sumber: {item.status}</Text>
                <View style={styles.row}>
                  <Button title={item.locked ? 'Dipakai' : 'Hapus'} disabled={busy || item.locked} onPress={() => remove(item)} />
                </View>
              </View>
            )}
          />
          <View style={styles.row}>
            <Button title="Muat ulang" disabled={busy} onPress={() => run()} />
            <Button title="Tutup" disabled={busy} onPress={onClose} />
          </View>
        </View>
      </View>
    </Modal>
  );
}

const useStyles = themed((c) => ({
  shade: { flex: 1, justifyContent: 'center', padding: 12, backgroundColor: c.shade },
  dialog: { backgroundColor: c.surface, padding: 16, gap: 10, borderRadius: 24, maxHeight: '90%' },
  title: { fontWeight: 'bold' },
  row: { flexDirection: 'row', gap: 8, justifyContent: 'flex-end' },
  entry: { paddingVertical: 8, gap: 2, borderBottomWidth: 1, borderColor: c.line },
  dim: { color: c.dim },
  warn: { color: c.draft },
}));
