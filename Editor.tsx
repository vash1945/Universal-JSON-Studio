import { useState } from 'react';
import { Alert, Modal, Switch, View } from 'react-native';
import { Button, Chip, Text, TextInput, themed, useColors } from './ui';
import { decode, encode, typeOf, type Type } from './value';

const TYPES: [Type, string][] = [['s', 'String'], ['n', 'Number'], ['b', 'Boolean'], ['z', 'Null']];

type Props = { raw: string; onCancel: () => void; onApply: (raw: string) => void };

/** Dipasang hanya saat mengedit, jadi state-nya selalu mulai dari `raw`. */
export default function Editor({ raw, onCancel, onApply }: Props) {
  const styles = useStyles();
  const c = useColors();
  const [type, setType] = useState<Type>(typeOf(raw));
  const [text, setText] = useState(() => decode(raw));

  const change = (next: Type) => {
    setType(next);
    if (next === 'b') setText(text === 'true' ? 'true' : 'false');
  };
  const apply = () => {
    const out = encode(type, text, raw);
    if (out === null) Alert.alert('Angka tidak valid', 'Contoh yang sah: 12, -3.5, 1e9');
    else onApply(out);
  };

  return (
    <Modal visible transparent onRequestClose={onCancel}>
      <View style={styles.shade}>
        <View style={styles.dialog}>
          <View style={styles.row}>
            {TYPES.map(([code, label]) => (
              <Chip key={code} label={label} on={type === code} press={() => change(code)} />
            ))}
          </View>
          {type === 'z' ? (
            <Text>null</Text>
          ) : type === 'b' ? (
            <View style={styles.row}>
              <Switch value={text === 'true'} onValueChange={(v) => setText(String(v))} trackColor={{ true: c.primary }} />
              <Text>{text === 'true' ? 'true' : 'false'}</Text>
            </View>
          ) : (
            <TextInput
              key={type}
              style={styles.input}
              multiline={type === 's'}
              keyboardType={type === 'n' ? 'numbers-and-punctuation' : 'default'}
              autoFocus
              autoCapitalize="none"
              autoCorrect={false}
              value={text}
              onChangeText={setText}
            />
          )}
          <View style={styles.row}>
            <Button title="Batal" onPress={onCancel} />
            <Button title="Terapkan" onPress={apply} />
          </View>
        </View>
      </View>
    </Modal>
  );
}

const useStyles = themed((c) => ({
  shade: { flex: 1, justifyContent: 'center', padding: 24, backgroundColor: c.shade },
  dialog: { backgroundColor: c.surface, padding: 20, gap: 12, borderRadius: 24 },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, alignItems: 'center' },
  input: { borderWidth: 1, borderColor: c.line, borderRadius: 4, padding: 10, maxHeight: 200 },
}));
