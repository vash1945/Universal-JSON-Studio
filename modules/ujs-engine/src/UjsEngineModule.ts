import { NativeModule, requireNativeModule } from 'expo';

declare class UjsEngineModule extends NativeModule<{}> {
  /** null bila dibatalkan. */
  pick(): Promise<{ uri: string; name: string } | null>;
  open(uri: string, lines: boolean): Promise<string>;
  children(uri: string, parent: number, offset: number, limit: number): Promise<string>;
  save(uri: string, patches: string): Promise<string>;
  restore(uri: string): Promise<string>;
  freeSpace(): number;
  library(id: string, name: string): Promise<string>;
  getTheme(): string;
  setTheme(value: string): void;
  selfTest(): Promise<string>;
  recover(uri: string, lines: boolean): Promise<string>;
  createDocument(name: string): Promise<string | null>;
  saveRecovered(source: string, target: string): Promise<string>;
  read(uri: string, start: number, end: number): Promise<string>;
  backup(uri: string, op: 'list' | 'create' | 'restore' | 'delete' | 'detail' | 'detail-jsonl', name: string): Promise<string>;
  raw(uri: string, op: string, a: number, b: number, value: string): Promise<string>;
  searchStart(uri: string, query: string, inKey: boolean, inValue: boolean, types: string, drafts: string, collect: string): Promise<string>;
  searchStep(slot: number, limit: number): Promise<string>;
}

export default requireNativeModule<UjsEngineModule>('UjsEngine');
