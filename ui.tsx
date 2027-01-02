// Komponen kecil bergaya Material Design 3 dan tema, tanpa dependency.
import { createContext, useContext, useMemo, type ReactNode } from 'react';
import {
  Pressable, StyleSheet, Text as RNText, TextInput as RNTextInput,
  type TextInputProps, type TextProps, type TextStyle, type ViewStyle,
} from 'react-native';

export const light = {
  bg: '#ffffff', surface: '#f1f5f9', text: '#17202a', dim: '#5f6b7a', line: '#c7cdd4',
  primary: '#2196f3', onPrimary: '#ffffff', off: '#e0e0e0', onOff: '#9e9e9e',
  mark: '#ffecb3', draft: '#b3541e', str: '#2e7d32', num: '#1565c0', key: '#00695c', shade: '#0008',
};
export type Colors = typeof light;
export const dark: Colors = {
  bg: '#101418', surface: '#1c2229', text: '#e3e8ee', dim: '#a9b4c0', line: '#3c4650',
  primary: '#64b5f6', onPrimary: '#08233b', off: '#2c333a', onOff: '#6f7a85',
  mark: '#5c4a00', draft: '#ffb77c', str: '#a5d6a7', num: '#90caf9', key: '#80cbc4', shade: '#000b',
};

export const ThemeContext = createContext<Colors>(light);
export const useColors = () => useContext(ThemeContext);

/** Stylesheet yang dibuat ulang saat tema berganti. */
export function themed<const T extends Record<string, ViewStyle | TextStyle>>(make: (c: Colors) => T) {
  return () => {
    const c = useColors();
    return useMemo(() => StyleSheet.create(make(c)), [c]);
  };
}

export function Text({ style, ...props }: TextProps) {
  const c = useColors();
  return <RNText {...props} style={[{ color: c.text }, style]} />;
}

export function TextInput({ style, ...props }: TextInputProps) {
  const c = useColors();
  return <RNTextInput placeholderTextColor={c.dim} selectionColor={c.primary} {...props} style={[{ color: c.text }, style]} />;
}

export function Button({ title, onPress, disabled }: { title: string; onPress: () => void; disabled?: boolean }) {
  const c = useColors();
  return (
    <Pressable
      accessibilityRole="button"
      disabled={disabled}
      onPress={onPress}
      android_ripple={{ color: c.line }}
      style={{ backgroundColor: disabled ? c.off : c.primary, borderRadius: 20, paddingHorizontal: 16, paddingVertical: 9, overflow: 'hidden' }}>
      <RNText style={{ color: disabled ? c.onOff : c.onPrimary, fontWeight: '500', textAlign: 'center' }}>{title}</RNText>
    </Pressable>
  );
}

export function Chip({ label, on, press }: { label: string; on: boolean; press: () => void }): ReactNode {
  const c = useColors();
  return (
    <Pressable
      onPress={press}
      accessibilityState={{ selected: on }}
      style={{ borderWidth: 1, borderColor: on ? c.primary : c.line, backgroundColor: on ? c.primary : 'transparent', borderRadius: 8, paddingHorizontal: 12, paddingVertical: 6 }}>
      <RNText style={{ color: on ? c.onPrimary : c.text }}>{label}</RNText>
    </Pressable>
  );
}
