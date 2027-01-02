import { useEffect, useRef, useState } from 'react';
import { Alert, FlatList, Modal, View } from 'react-native';
import { Button, Text, TextInput, themed } from './ui';
import Engine from './modules/ujs-engine/src/UjsEngineModule';
import { call } from './engine';
import { highlight } from './highlight';

const SMALL = 100_000;
const PAGE = 4096;

type State = { len: number; undo: number; redo: number; dirty: boolean };
type Win = State & { start: number; end: number; line: number; lineStart: boolean; inString: boolean; utf8: boolean; text: string };
type Props = {
  uri: string;
  lines: boolean;
  active: boolean;
  /** Ada draft dari tab lain: Raw hanya baca. */
  locked: boolean;
  reload: number;
  disabled: boolean;
  onDirty: (dirty: boolean) => void;
  onSaved: (message: string) => void;
};

export default function RawView({ uri, lines, active, locked, reload, disabled, onDirty, onSaved }: Props) {
  const styles = useStyles();
  const [win, setWin] = useState<Win | null>(null);
  const [edit, setEdit] = useState<{ start: number; end: number; text: string } | null>(null);
  const [line, setLine] = useState('');
  const [query, setQuery] = useState('');
  const [mark, setMark] = useState('');
  const [errorAt, setErrorAt] = useState<number | null>(null);
  const [info, setInfo] = useState('');
  const [busy, setBusy] = useState(false);
  const opened = useRef(-1);
  const lastLine = useRef(1);
  const next = useRef(0);
  const cancelled = useRef(false);
  const off = busy || disabled;

  const raw = <T,>(op: string, a = 0, b = 0, value = '') => call<T>(Engine.raw(uri, op, a, b, value));

  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    try {
      await task();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setInfo(message);
      const byte = /\[byte (\d+)\]/.exec(message);
      setErrorAt(byte ? Number(byte[1]) : null);
    } finally {
      setBusy(false);
    }
  };

  const show = (w: Win) => {
    setWin(w);
    lastLine.current = w.line;
    onDirty(w.dirty);
  };
  const go = async (a: number, exact = false) => show(await raw<Win>('window', a, exact ? 1 : 0));

  useEffect(() => {
    if (!active || opened.current === reload) return;
    opened.current = reload;
    run(async () => {
      setWin(null);
      setInfo('Mengindeks…');
      await raw('open', 0, 0, lines ? 'jsonl' : 'json');
      try {
        show(await raw<Win>('line', lastLine.current));
      } catch {
        await go(0);
      }
      setInfo('');
    });
  }, [active, reload]);

  const search = (from: number) =>
    run(async () => {
      cancelled.current = false;
      let at = from;
      for (;;) {
        const r = await raw<{ found: number; next: number; done: boolean }>('find', at, 0, query);
        if (cancelled.current) return setInfo('Dibatalkan.');
        if (r.found >= 0) {
          next.current = r.next;
          setMark(query.toLowerCase());
          await go(Math.max(0, r.found - 400));
          return setInfo('Ditemukan. "Lagi" untuk berikutnya.');
        }
        if (r.done) {
          next.current = 0;
          return setInfo('Tidak ada lagi.');
        }
        at = r.next;
        setInfo(`Mencari… ${(at / 1e6).toFixed(0)} MB`);
      }
    });

  const startEdit = () =>
    run(async () => {
      if (!win) return;
      const w = win.len <= SMALL ? await raw<Win>('window', 0, 2) : win;
      if (!w.utf8) return setInfo('Bagian ini bukan UTF-8 valid; hanya bisa dibaca.');
      setEdit({ start: w.start, end: w.end, text: w.text });
    });

  // Setelah isi berubah, tampilkan lagi di sekitar posisi yang sama.
  const change = (op: 'edit' | 'undo' | 'redo', a = 0, b = 0, value = '') =>
    run(async () => {
      const at = win?.start ?? 0;
      await raw(op, a, b, value);
      setEdit(null);
      setErrorAt(null);
      setInfo('');
      await go(at);
    });

  const confirm = (title: string, ok: () => void) =>
    Alert.alert(title, '', [{ text: 'Batal', style: 'cancel' }, { text: 'Ya', onPress: ok }]);

  const save = () =>
    confirm('Validasi lalu simpan ke file asli?', () =>
      run(async () => {
        setInfo('Memvalidasi dan menyimpan…');
        const r = await raw<{ unchanged: number }>('save');
        onDirty(false);
        onSaved(`Tersimpan. ${r.unchanged} byte tak diedit terverifikasi identik.`);
      }),
    );

  const discard = () =>
    confirm('Buang semua perubahan Raw?', () => {
      opened.current = -1;
      run(async () => {
        await raw('open', 0, 0, lines ? 'jsonl' : 'json');
        opened.current = reload;
        await go(win?.start ?? 0);
        setInfo('Draft dibuang.');
      });
    });

  const format = (op: 'pretty' | 'minify', label: string) =>
    confirm(`${label} lalu simpan ke file asli? Hanya spasi dan baris yang berubah; backup dibuat dulu.`, () =>
      run(async () => {
        setInfo('Memformat…');
        const r = await raw<{ written: boolean }>(op);
        if (!r.written) return setInfo(`File sudah dalam bentuk ${label}.`);
        setInfo('');
        onSaved(`${label} tersimpan. Isi diverifikasi tidak berubah.`);
      }),
    );

  const rows = win ? win.text.split('\n') : [];
  if (rows.length > 1 && rows[rows.length - 1] === '') rows.pop();

  return (
    <View style={styles.fill}>
      <View style={styles.bar}>
        <TextInput style={styles.input} value={line} onChangeText={setLine} keyboardType="number-pad" placeholder="Baris" />
        <Button title="Ke baris" disabled={off || !Number(line)} onPress={() => run(async () => { setInfo(''); show(await raw<Win>('line', Number(line))); })} />
        <TextInput style={styles.input} value={query} onChangeText={(q) => { setQuery(q); next.current = 0; }} placeholder="Cari teks" autoCapitalize="none" autoCorrect={false} />
        <Button title="Cari" disabled={off || !query} onPress={() => search(0)} />
        <Button title="Lagi" disabled={off || !next.current} onPress={() => search(next.current)} />
        <Button title="Batal" disabled={!busy} onPress={() => (cancelled.current = true)} />
      </View>
      <View style={styles.bar}>
        <Button title="‹" disabled={off || !win || win.start === 0} onPress={() => run(() => go(Math.max(0, win!.start - PAGE)))} />
        <Button title="›" disabled={off || !win || win.end >= win.len} onPress={() => run(() => go(win!.end, true))} />
        <Button title="Edit" disabled={off || !win || locked} onPress={startEdit} />
        <Button title={`Undo ${win?.undo ?? 0}`} disabled={off || locked || !win?.undo} onPress={() => change('undo')} />
        <Button title={`Redo ${win?.redo ?? 0}`} disabled={off || locked || !win?.redo} onPress={() => change('redo')} />
        <Button title="Simpan" disabled={off || !win?.dirty} onPress={save} />
        {!lines && <Button title="Pretty" disabled={off || !win || locked || win.dirty} onPress={() => format('pretty', 'Pretty Print')} />}
        <Button title="Minify" disabled={off || !win || locked || win.dirty} onPress={() => format('minify', 'Minify')} />
        <Button title="Buang" disabled={off || !win?.undo} onPress={discard} />
      </View>
      {!!info && <Text selectable>{info}</Text>}
      {errorAt !== null && <Button title="Ke lokasi error" disabled={off} onPress={() => run(() => go(Math.max(0, errorAt - 400)))} />}
      {locked && <Text>Hanya baca: simpan dulu draft dari Pohon/Tabel/Koleksi.</Text>}
      {win && (
        <Text style={styles.dim}>
          Baris {win.line} · byte {win.start}–{win.end} dari {win.len}
        </Text>
      )}
      <FlatList
        data={rows}
        extraData={[win, mark]}
        keyExtractor={(_, i) => `${win?.start}:${i}`}
        renderItem={({ item, index }) => (
          <View style={[styles.line, !!mark && item.toLowerCase().includes(mark) && styles.mark]}>
            <Text style={styles.gutter}>
              {index === 0 && !win!.lineStart ? '↳' : ''}
              {win!.line + index}
            </Text>
            <Text style={styles.code} selectable>
              {highlight(item, index === 0 && win!.inString).map((t, i) => (
                <Text key={i} style={styles[t.kind]}>{t.text}</Text>
              ))}
            </Text>
          </View>
        )}
      />
      <Modal visible={!!edit} transparent onRequestClose={() => setEdit(null)}>
        <View style={styles.shade}>
          <View style={styles.dialog}>
            <Text>{win && win.len <= SMALL ? 'Edit seluruh file' : 'Edit potongan ini'}</Text>
            <TextInput
              style={styles.editor}
              multiline
              textAlignVertical="top"
              autoCapitalize="none"
              autoCorrect={false}
              value={edit?.text ?? ''}
              onChangeText={(text) => setEdit((e) => e && { ...e, text })}
            />
            <View style={styles.bar}>
              <Button title="Batal" onPress={() => setEdit(null)} />
              <Button title="Terapkan" disabled={busy} onPress={() => edit && change('edit', edit.start, edit.end, edit.text)} />
            </View>
          </View>
        </View>
      </Modal>
    </View>
  );
}

const useStyles = themed((c) => ({
  fill: { flex: 1, gap: 6 },
  bar: { flexDirection: 'row', flexWrap: 'wrap', gap: 6, alignItems: 'center' },
  input: { borderWidth: 1, borderColor: c.line, borderRadius: 4, paddingHorizontal: 8, paddingVertical: 4, minWidth: 90, color: c.text },
  dim: { color: c.dim },
  line: { flexDirection: 'row', gap: 8 },
  mark: { backgroundColor: c.mark },
  gutter: { minWidth: 48, textAlign: 'right', color: c.dim, fontFamily: 'monospace' },
  code: { flex: 1, fontFamily: 'monospace', color: c.text },
  key: { color: c.key },
  string: { color: c.str },
  number: { color: c.num },
  word: { color: c.draft },
  punct: { color: c.dim },
  plain: { color: c.text },
  shade: { flex: 1, justifyContent: 'center', padding: 12, backgroundColor: c.shade },
  dialog: { backgroundColor: c.surface, padding: 12, gap: 8, borderRadius: 8, maxHeight: '90%' },
  editor: { borderWidth: 1, borderColor: c.line, padding: 8, height: 320, color: c.text, fontFamily: 'monospace' },
}));
