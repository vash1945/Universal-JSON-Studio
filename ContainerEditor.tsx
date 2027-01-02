import { useState } from 'react';
import { Alert, Modal, ScrollView, View } from 'react-native';
import { parseMembers, rebuild, type Added, type Edit } from './members';
import { Button, Text, TextInput, themed } from './ui';

type Props = { text: string; onCancel: () => void; onApply: (text: string) => void };

const valid = (v: string) => {
  try {
    JSON.parse(v);
    return true;
  } catch {
    return false;
  }
};

/** Editor anggota Object/Array: ubah, hapus, tambah. */
export default function ContainerEditor({ text, onCancel, onApply }: Props) {
  const styles = useStyles();
  const object = text[0] === '{';
  const [members] = useState(() => parseMembers(text));
  const [edits, setEdits] = useState<Edit[]>(() => members.map((m) => ({ value: m.value, removed: false })));
  const [added, setAdded] = useState<Added[]>([]);

  const edit = (i: number, change: Partial<Edit>) => setEdits((e) => e.map((x, n) => (n === i ? { ...x, ...change } : x)));
  const add = (i: number, change: Partial<Added>) => setAdded((a) => a.map((x, n) => (n === i ? { ...x, ...change } : x)));

  const apply = () => {
    const values = [...edits.filter((e) => !e.removed), ...added].map((e) => e.value);
    if (!values.every(valid)) {
      return Alert.alert('Tidak valid', 'Setiap nilai harus JSON: "teks", angka, true, false, null, {…}, atau […].');
    }
    if (object) {
      const keys = [...members.filter((_, i) => !edits[i].removed).map((m) => m.key), ...added.map((a) => a.key)];
      const before = members.length - new Set(members.map((m) => m.key)).size;
      // Key kembar yang sudah ada dibiarkan; yang baru ditolak.
      if (keys.length - new Set(keys).size > before) return Alert.alert('Key kembar', 'Key baru sudah dipakai.');
    }
    onApply(rebuild(text, edits, added));
  };

  const input = { autoCapitalize: 'none' as const, autoCorrect: false, multiline: true };

  return (
    <Modal visible transparent onRequestClose={onCancel}>
      <View style={styles.shade}>
        <View style={styles.dialog}>
          <Text>{object ? 'Edit Object' : 'Edit Array'} (nilai ditulis sebagai JSON)</Text>
          <ScrollView keyboardShouldPersistTaps="handled">
            {members.map((m, i) => (
              <View key={i} style={styles.row}>
                <Text style={styles.key}>{m.key ?? `[${i}]`}</Text>
                <TextInput {...input} style={[styles.input, edits[i].removed && styles.removed]} editable={!edits[i].removed} value={edits[i].value} onChangeText={(value) => edit(i, { value })} />
                <Button title={edits[i].removed ? 'Urung' : 'Hapus'} onPress={() => edit(i, { removed: !edits[i].removed })} />
              </View>
            ))}
            {added.map((a, i) => (
              <View key={`new${i}`} style={styles.row}>
                {object && <TextInput {...input} style={styles.keyInput} placeholder="key" value={a.key} onChangeText={(key) => add(i, { key })} />}
                <TextInput {...input} style={styles.input} placeholder="nilai" value={a.value} onChangeText={(value) => add(i, { value })} />
                <Button title="×" onPress={() => setAdded(added.filter((_, n) => n !== i))} />
              </View>
            ))}
          </ScrollView>
          <View style={styles.row}>
            <Button title="Tambah" onPress={() => setAdded([...added, { key: '', value: 'null' }])} />
            <Button title="Batal" onPress={onCancel} />
            <Button title="Terapkan" onPress={apply} />
          </View>
        </View>
      </View>
    </Modal>
  );
}

const useStyles = themed((c) => ({
  shade: { flex: 1, justifyContent: 'center', padding: 12, backgroundColor: c.shade },
  dialog: { backgroundColor: c.surface, padding: 16, gap: 12, borderRadius: 24, maxHeight: '90%' },
  row: { flexDirection: 'row', gap: 8, alignItems: 'center', paddingVertical: 4 },
  key: { width: 80, fontWeight: 'bold' },
  keyInput: { width: 80, borderWidth: 1, borderColor: c.line, borderRadius: 4, padding: 6 },
  input: { flex: 1, borderWidth: 1, borderColor: c.line, borderRadius: 4, padding: 6 },
  removed: { textDecorationLine: 'line-through', color: c.dim },
}));
