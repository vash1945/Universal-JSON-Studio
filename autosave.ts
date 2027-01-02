/** Tiap simpan membuat salinan penuh, jadi auto-save hanya untuk file kecil. */
export const AUTOSAVE_MAX = 10 * 1024 * 1024;
export const AUTOSAVE_DELAY = 3000;

export const autoSaveAllowed = (bytes: number) => bytes <= AUTOSAVE_MAX;

// Dialog yang memegang posisi byte lama (edit massal) menahan auto-save.
let holds = 0;
export const holdAutoSave = () => {
  holds++;
  return () => {
    holds--;
  };
};
export const autoSaveHeld = () => holds > 0;
