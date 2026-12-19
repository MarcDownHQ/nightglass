export function serverAddress(text: string, fallback = 'https://') {
  const raw = text.trimStart();
  const scheme = raw.match(/^https?:\/\//i)?.[0];
  const prefix = scheme?.toLowerCase() ?? fallback;
  const address = raw.slice(scheme?.length ?? 0).replace(/^\/\//, '');
  if (!address || /^[a-z][a-z0-9+.-]*:\/\//i.test(address)) return { prefix, address, value: address };
  return { prefix, address, value: prefix + address };
}
