import { invoke } from '@tauri-apps/api/core';
import type { Field } from './models';

export function sourceField(field: Field, raw: string) {
  if (field.kind === 'url' || field.kind === 'location') {
    return invoke<string>('parse_location', { input: raw, files: field.kind === 'location' });
  }
  return field.kind === 'mac' ? raw.trim() : raw;
}

export function hiddenField(field: Field, saved?: string) {
  if (field.kind === 'secret' || field.kind === 'mac' || field.kind === 'location') return true;
  if (field.kind !== 'url' || !saved) return false;
  try {
    const url = new URL(saved);
    return !!(url.username || url.password || url.search || url.hash);
  } catch {
    return true;
  }
}

export function sameOrigin(left?: string, right?: string) {
  if (left === right) return true;
  if (!left || !right) return false;
  try {
    const origin = new URL(left).origin;
    return origin !== 'null' && origin === new URL(right).origin;
  } catch {
    return false;
  }
}
