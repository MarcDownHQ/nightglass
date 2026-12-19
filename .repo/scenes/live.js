window.violations = [];
document.addEventListener('securitypolicyviolation', (event) => window.violations.push(event.effectiveDirective));
const channels = ['North Coast', 'City Lights', 'Studio One', 'Nature', 'Travel', 'The Stage', 'Jazz', 'Harbour'].map((name, i) => ({
  id: String(i + 1), name, number: i + 1, group: i < 4 ? 'Local' : 'Culture', headers: {},
  stream: '', logo: i === 0 ? 'https://images.invalid/coast.svg' : null, epgId: null,
}));
const catalog = { channels, movies: [], series: [], epgUrl: null };
const replies = {
  providers: [], sources_load: [{ id: 'one', name: 'Local guide', provider: 'm3u', config: {} }],
  catalog, catalog_cached: catalog, automation: { NG_SECTION: 'LIVE' },
  android_migration: {}, device: { tv: false }, nearby_peers: [],
};
window.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
  transformCallback: () => 1,
  invoke: async (command) => replies[command] ?? null,
};
