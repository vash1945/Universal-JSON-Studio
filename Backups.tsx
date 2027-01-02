import { useEffect, useState } from 'react';
import { Alert, FlatList, Modal, View } from 'react-native';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { call } from './engine';
import { Button, Text, themed } from './ui';

type Item = { name: string; size: number; time: number };
type Props = { uri: string; onClose: () => void; onRestored: () => void };

const size = (n: number) => (n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);

export default function Backups({ uri, onClose, onRestored }: Props) {
  const styles = useStyles();
  const [items, setItems] = useState<Item[]>([]);
  const [info, setInfo] = useState('');
  const [busy, setBusy] = useState(false);

  const run = async (op: 'list' | 'create' | 'restore', name = '') => {
    setBusy(true);
    setInfo(op === 'list' ? 'Memuat…' : 'Memproses…');
    try {
      setItems((await call<{ items: Item[] }>(Engine.backup(uri, op, name))).items);
      setInfo(op === 'create' ? 'Backup dibuat dan terverifikasi.' : '');
      if (op === 'restore') onRestored();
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

  return (
    <Modal visible transparent onRequestClose={() => { if (!busy) onClose(); }}>
      <View style={styles.shade}>
        <View style={styles.dialog}>
          <Text style={styles.title}>Backup file ini ({items.length})</Text>
          {!!info && <Text>{info}</Text>}
          <FlatList
            data={items}
            keyExtractor={(b) => b.name}
            renderItem={({ item }) => (
              <View style={styles.row}>
                <View style={styles.fill}>
                  <Text>{new Date(item.time).toLocaleString()}</Text>
                  <Text style={styles.dim}>{size(item.size)}</Text>
                </View>
                <Button title="Pulihkan" disabled={busy} onPress={() => restore(item)} />
              </View>
            )}
          />
          <View style={styles.row}>
            <Button title="Buat backup" disabled={busy} onPress={() => run('create')} />
            <Button title="Tutup" disabled={busy} onPress={onClose} />
          </View>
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
  fill: { flex: 1 },
  dim: { color: c.dim },
}));
