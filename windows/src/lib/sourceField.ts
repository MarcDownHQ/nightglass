import { invoke } from '@tauri-apps/api/core';
import type { Field } from './models';

export function sourceField(field: Field, raw: string) {
  if (field.kind === 'url' || field.kind === 'location') {
    return invoke<string>('parse_location', { input: raw, files: field.kind === 'location' });
  }
  return field.kind === 'mac' ? raw.trim() : raw;
}
