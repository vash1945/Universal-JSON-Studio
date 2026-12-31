import * as DocumentPicker from 'expo-document-picker';
import { useState } from 'react';
import { Button, ScrollView, StyleSheet, Text, View } from 'react-native';
import Engine from './modules/ujs-engine/src/UjsEngineModule';

type Picked = { uri: string; name: string; lines: boolean };

export default function App() {
  const [file, setFile] = useState<Picked | null>(null);
  const [log, setLog] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);

  const add = (s: string) => setLog((l) => [s, ...l]);

  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    try {
      await task();
    } catch (e) {
      add(`Gagal: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const open = () =>
    run(async () => {
      const r = await DocumentPicker.getDocumentAsync({ type: '*/*', copyToCacheDirectory: false });
      if (r.canceled) return;
      const { uri, name } = r.assets[0];
      const ext = name.toLowerCase().split('.').pop();
      if (ext !== 'json' && ext !== 'jsonl') return add(`${name}: bukan .json atau .jsonl`);
      const picked = { uri, name, lines: ext === 'jsonl' };
      setFile(picked);
      add(`${name}\n${await Engine.scan(uri, picked.lines)}`);
    });

  const saveCopy = () =>
    run(async () => {
      if (!file) return;
      const dst = await Engine.createDocument(`salinan-${file.name}`);
      if (!dst) return;
      add(`Simpan: ${await Engine.copy(file.uri, dst, file.lines)}`);
      add(`Cek salinan: ${await Engine.scan(dst, file.lines)}`);
    });

  return (
    <View style={styles.screen}>
      <Button title="Buka file" onPress={open} disabled={busy} />
      <Button title="Simpan salinan" onPress={saveCopy} disabled={busy || !file} />
      {busy && <Text>Memproses…</Text>}
      <ScrollView>
        {log.map((s, i) => (
          <Text key={log.length - i} selectable style={styles.item}>{s}</Text>
        ))}
      </ScrollView>
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, padding: 16, paddingTop: 56, paddingBottom: 48, gap: 12, backgroundColor: '#fff' },
  item: { marginBottom: 16, fontFamily: 'monospace' },
});
