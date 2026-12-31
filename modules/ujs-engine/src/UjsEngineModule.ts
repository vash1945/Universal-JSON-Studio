import { NativeModule, requireNativeModule } from 'expo';

declare class UjsEngineModule extends NativeModule<{}> {
  /** Mengembalikan teks JSON berisi ScanResult atau { failure }. */
  scan(uri: string, lines: boolean): Promise<string>;
  copy(src: string, dst: string, lines: boolean): Promise<string>;
  /** null bila dibatalkan. */
  createDocument(name: string): Promise<string | null>;
}

export default requireNativeModule<UjsEngineModule>('UjsEngine');
