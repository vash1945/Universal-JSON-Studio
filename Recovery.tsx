import { useState } from 'react';
import { Modal, ScrollView, View } from 'react-native';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { call } from './engine';
import { Button, Text, themed } from './ui';

type Result = {
  commas: number; closers: string; discarded: number; dropped: number; droppedLines: number[];
  lossless: boolean; bytes: number; preview: string;
};
type Props = { uri: string; name: string; lines: boolean; onClose: () => void; onOpen: (uri: string, name: string) => void };

/** File asli tidak pernah ditulis. Hasil hanya disimpan setelah disetujui, sebagai file baru. */
export default function Recovery({ uri, name, lines, onClose, onOpen }: Props) {
  const styles = useStyles();
  const [result, setResult] = useState<Result | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const [info, setInfo] = useState('Pemulihan dikerjakan pada salinan sementara. File asli tidak diubah.');
  const [busy, setBusy] = useState(false);

  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    try {
      await task();
    } catch (e) {
      setInfo(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const attempt = () =>
    run(async () => {
      setInfo('Memulihkan…');
      setResult(await call<Result>(Engine.recover(uri, lines)));
      setInfo('Periksa hasilnya sebelum menyimpan.');
    });

  const save = () =>
    run(async () => {
      const target = await Engine.createDocument(`pulih-${name}`);
      if (!target) return;
      setInfo('Menyimpan…');
      await call(Engine.saveRecovered(uri, target));
      setSaved(target);
      setInfo('Tersimpan sebagai file baru dan terverifikasi. File asli tetap seperti semula.');
    });

  return (
    <Modal visible transparent onRequestClose={() => { if (!busy) onClose(); }}>
      <View style={styles.shade}>
        <View style={styles.dialog}>
          <Text style={styles.title}>Recovery Mode: {name}</Text>
          <Text>{info}</Text>
          {result && (
            <>
              <Text style={!result.lossless && styles.warn}>
                {result.lossless
                  ? 'Tidak ada nilai yang dibuang.'
                  : 'Data TIDAK dapat dipastikan lengkap. Bandingkan dengan sumber aslinya.'}
              </Text>
              {!!result.commas && <Text>• {result.commas} koma berlebih dibuang</Text>}
              {!!result.discarded && <Text>• {result.discarded} byte di bagian akhir dibuang</Text>}
              {!!result.closers && <Text>• Ditutup paksa dengan {result.closers}; object/array terakhir mungkin tidak utuh</Text>}
              {!!result.dropped && (
                <Text>
                  • {result.dropped} baris rusak atau kosong dibuang (baris {result.droppedLines.join(', ')}
                  {result.dropped > result.droppedLines.length ? ', …' : ''})
                </Text>
              )}
              <Text style={styles.dim}>Awal hasil ({result.bytes} byte):</Text>
              <ScrollView style={styles.preview}>
                <Text selectable style={styles.code}>{result.preview}</Text>
              </ScrollView>
            </>
          )}
          <View style={styles.row}>
            {!result && <Button title="Coba pulihkan" disabled={busy} onPress={attempt} />}
            {result && !saved && <Button title="Setuju, simpan sebagai…" disabled={busy} onPress={save} />}
            {saved && <Button title="Buka hasil" disabled={busy} onPress={() => onOpen(saved, `pulih-${name}`)} />}
            <Button title="Tutup" disabled={busy} onPress={onClose} />
          </View>
        </View>
      </View>
    </Modal>
  );
}

const useStyles = themed((c) => ({
  shade: { flex: 1, justifyContent: 'center', padding: 12, backgroundColor: c.shade },
  dialog: { backgroundColor: c.surface, padding: 16, gap: 8, borderRadius: 24, maxHeight: '90%' },
  title: { fontWeight: 'bold' },
  warn: { color: c.draft, fontWeight: 'bold' },
  dim: { color: c.dim },
  preview: { maxHeight: 220, borderWidth: 1, borderColor: c.line, borderRadius: 4, padding: 8 },
  code: { fontFamily: 'monospace' },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, justifyContent: 'flex-end' },
}));
