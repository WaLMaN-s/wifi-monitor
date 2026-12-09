import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  AlertTriangle,
  BadgeCheck,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Download,
  ExternalLink,
  GitBranch,
  Globe,
  Package,
  RefreshCw,
  Search,
  Settings2,
  ShieldCheck,
  Sparkles,
  Store,
  Trash2,
} from 'lucide-react';
import {
  CATEGORY_META,
  MarketplaceCatalogResponse,
  MarketplacePackView,
  api,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';

type TypeFilter = 'all' | 'blocklist' | 'rule_pack';
type StatusFilter = 'all' | 'installed' | 'available';

export const Marketplace: React.FC = () => {
  const [catalog, setCatalog] = useState<MarketplaceCatalogResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [syncing, setSyncing] = useState(false);
  const [busyPackId, setBusyPackId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<{ kind: 'ok' | 'warn' | 'err'; text: string } | null>(
    null,
  );

  // Filter & pencarian
  const [search, setSearch] = useState('');
  const [categoryFilter, setCategoryFilter] = useState<string>('all');
  const [typeFilter, setTypeFilter] = useState<TypeFilter>('all');
  const [statusFilter, setStatusFilter] = useState<StatusFilter>('all');
  const [expandedPack, setExpandedPack] = useState<string | null>(null);

  // Pengaturan URL registry GitHub
  const [showSettings, setShowSettings] = useState(false);
  const [registryInput, setRegistryInput] = useState('');
  const [savingSettings, setSavingSettings] = useState(false);

  const showToast = (kind: 'ok' | 'warn' | 'err', text: string) => {
    setFeedback({ kind, text });
    window.setTimeout(() => setFeedback(null), 5000);
  };

  const loadCatalog = useCallback(async () => {
    setLoading(true);
    try {
      const res = await api.marketplace();
      setCatalog(res);
      setRegistryInput(res.registry_url);
    } catch (err) {
      showToast('err', err instanceof Error ? err.message : 'Gagal memuat katalog Marketplace');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadCatalog();
  }, [loadCatalog]);

  const handleSync = async () => {
    setSyncing(true);
    try {
      const res = await api.syncMarketplace();
      setCatalog(res.catalog);
      setRegistryInput(res.catalog.registry_url);
      const parts: string[] = [];
      if (res.updated_packs.length > 0) {
        parts.push(`${res.updated_packs.length} pack diperbarui`);
      }
      if (res.refreshed_blocklists > 0) {
        parts.push(`${res.refreshed_blocklists} blocklist disegarkan`);
      }
      showToast(
        'ok',
        parts.length > 0
          ? `Sinkronisasi GitHub selesai: ${parts.join(', ')}.`
          : 'Katalog Marketplace berhasil disinkronkan dari GitHub.',
      );
    } catch (err) {
      showToast('err', err instanceof Error ? err.message : 'Gagal sinkronisasi Marketplace');
    } finally {
      setSyncing(false);
    }
  };

  const handleInstall = async (pack: MarketplacePackView) => {
    setBusyPackId(pack.id);
    try {
      const res = await api.installMarketplacePack(pack.id);
      await loadCatalog();
      if (res.warning) {
        showToast('warn', `${pack.name} terpasang (v${res.version}). ${res.warning}`);
      } else {
        showToast(
          'ok',
          `${pack.name} (v${res.version}) berhasil dipasang (${res.applied_domains.toLocaleString('id-ID')} domain aktif).`,
        );
      }
    } catch (err) {
      showToast('err', err instanceof Error ? err.message : `Gagal memasang ${pack.name}`);
    } finally {
      setBusyPackId(null);
    }
  };

  const handleUninstall = async (pack: MarketplacePackView) => {
    setBusyPackId(pack.id);
    try {
      await api.uninstallMarketplacePack(pack.id);
      await loadCatalog();
      showToast('ok', `${pack.name} berhasil dihapus dari sistem.`);
    } catch (err) {
      showToast('err', err instanceof Error ? err.message : `Gagal menghapus ${pack.name}`);
    } finally {
      setBusyPackId(null);
    }
  };

  const handleSaveRegistry = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingSettings(true);
    try {
      const res = await api.updateMarketplaceSettings({ registry_url: registryInput.trim() });
      setCatalog(res);
      setRegistryInput(res.registry_url);
      setShowSettings(false);
      showToast('ok', 'URL Registry GitHub Marketplace berhasil diperbarui.');
    } catch (err) {
      showToast('err', err instanceof Error ? err.message : 'Gagal menyimpan pengaturan registry');
    } finally {
      setSavingSettings(false);
    }
  };

  const filteredPacks = useMemo(() => {
    if (!catalog) return [];
    const q = search.trim().toLowerCase();
    return catalog.packs.filter((p) => {
      if (categoryFilter !== 'all' && p.category !== categoryFilter) return false;
      if (typeFilter !== 'all' && p.type !== typeFilter) return false;
      if (statusFilter === 'installed' && !p.installed) return false;
      if (statusFilter === 'available' && p.installed) return false;
      if (q) {
        const hay = `${p.name} ${p.id} ${p.description} ${p.author} ${p.tags.join(' ')}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [catalog, search, categoryFilter, typeFilter, statusFilter]);

  const submitPackUrl = catalog?.repository
    ? `${catalog.repository.replace(/\/$/, '')}/issues/new?template=submit-marketplace-pack.yml`
    : 'https://github.com/WaLMaN-s/wifi-monitor/issues/new?template=submit-marketplace-pack.yml';

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="flex flex-wrap items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-sky-500/15 text-sky-400">
              <Store className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-xl font-bold text-white">Marketplace Blocklist & Rule Pack</h2>
              <p className="text-xs text-slate-400">
                Pasang paket blocklist & aturan komunitas 1-klik, dikelola dan divalidasi otomatis
                oleh GitHub Marketplace Bot
              </p>
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={handleSync}
            disabled={syncing || loading}
            className="inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-3 py-2 text-xs font-medium text-white transition hover:bg-sky-500 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${syncing ? 'animate-spin' : ''}`} />
            {syncing ? 'Menyinkronkan...' : 'Sync dari GitHub'}
          </button>

          <a
            href={submitPackUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-3 py-2 text-xs font-medium text-emerald-300 transition hover:bg-emerald-500/20"
          >
            <GitBranch className="h-3.5 w-3.5" />
            Submit Pack via GitHub Bot
            <ExternalLink className="h-3 w-3" />
          </a>

          <button
            onClick={() => setShowSettings((v) => !v)}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-xs font-medium text-slate-300 transition hover:bg-slate-800"
          >
            <Settings2 className="h-3.5 w-3.5" />
            Registry
          </button>
        </div>
      </div>

      {/* Feedback Banner */}
      {feedback && (
        <div
          className={`flex items-center gap-2 rounded-xl border px-4 py-3 text-xs ${
            feedback.kind === 'ok'
              ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-200'
              : feedback.kind === 'warn'
                ? 'border-amber-500/40 bg-amber-500/10 text-amber-200'
                : 'border-red-500/40 bg-red-500/10 text-red-200'
          }`}
        >
          {feedback.kind === 'ok' ? (
            <CheckCircle2 className="h-4 w-4 shrink-0" />
          ) : (
            <AlertTriangle className="h-4 w-4 shrink-0" />
          )}
          <span>{feedback.text}</span>
        </div>
      )}

      {/* Registry Settings Panel */}
      {showSettings && (
        <form
          onSubmit={handleSaveRegistry}
          className="rounded-xl border border-slate-800 bg-slate-900/80 p-4 space-y-3"
        >
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold text-white">Sumber Registry GitHub Marketplace</h3>
            <span className="text-[11px] text-slate-400">
              Kosongkan lalu simpan untuk kembali ke default
            </span>
          </div>
          <div className="flex flex-col gap-2 sm:flex-row">
            <input
              type="url"
              value={registryInput}
              onChange={(e) => setRegistryInput(e.target.value)}
              placeholder="https://raw.githubusercontent.com/<user>/<repo>/main/marketplace/index.json"
              className="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-slate-100 placeholder:text-slate-500 focus:border-sky-500 focus:outline-none"
            />
            <button
              type="submit"
              disabled={savingSettings}
              className="rounded-lg bg-sky-600 px-4 py-2 text-xs font-medium text-white hover:bg-sky-500 disabled:opacity-50"
            >
              {savingSettings ? 'Menyimpan...' : 'Simpan URL'}
            </button>
          </div>
        </form>
      )}

      {/* Summary Strip */}
      {catalog && (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <div className="flex items-center justify-between text-xs text-slate-400">
              <span>Status Katalog GitHub</span>
              <Globe className="h-4 w-4 text-sky-400" />
            </div>
            <div className="mt-2 flex items-center gap-2">
              <span
                className={`h-2 w-2 rounded-full ${
                  catalog.source === 'remote' ? 'bg-emerald-400' : 'bg-amber-400'
                }`}
              />
              <span className="text-sm font-semibold text-white">
                {catalog.source === 'remote' ? 'Terhubung ke GitHub' : 'Katalog Lokal (Fallback)'}
              </span>
            </div>
            <p className="mt-1 truncate text-[11px] text-slate-500">
              {catalog.remote_error
                ? catalog.remote_error
                : `Diperbarui: ${formatDateTime(catalog.generated_at)}`}
            </p>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <div className="flex items-center justify-between text-xs text-slate-400">
              <span>Total Pack Tersedia</span>
              <Package className="h-4 w-4 text-violet-400" />
            </div>
            <div className="mt-2 text-2xl font-bold text-white">{catalog.packs.length}</div>
            <p className="mt-1 text-[11px] text-slate-500">Blocklist & Rule Pack terkurasi</p>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <div className="flex items-center justify-between text-xs text-slate-400">
              <span>Pack Terpasang</span>
              <ShieldCheck className="h-4 w-4 text-emerald-400" />
            </div>
            <div className="mt-2 text-2xl font-bold text-emerald-400">
              {catalog.installed_count}
            </div>
            <p className="mt-1 text-[11px] text-slate-500">Aktif di mesin klasifikasi DNS</p>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <div className="flex items-center justify-between text-xs text-slate-400">
              <span>Pembaruan Tersedia</span>
              <Sparkles className="h-4 w-4 text-amber-400" />
            </div>
            <div className="mt-2 text-2xl font-bold text-amber-300">
              {catalog.updates_available}
            </div>
            <p className="mt-1 text-[11px] text-slate-500">
              {catalog.updates_available > 0
                ? 'Klik Sync dari GitHub untuk update'
                : 'Semua pack sudah versi terbaru'}
            </p>
          </div>
        </div>
      )}

      {/* Search & Filter Toolbar */}
      <div className="flex flex-col gap-3 rounded-xl border border-slate-800 bg-slate-900/60 p-4">
        <div className="flex flex-col gap-3 md:flex-row md:items-center">
          <div className="relative flex-1">
            <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-slate-500" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Cari pack judol, pornografi, anti-bypass, whitelist, author..."
              className="w-full rounded-lg border border-slate-800 bg-slate-950 py-2 pl-9 pr-3 text-xs text-slate-100 placeholder:text-slate-500 focus:border-sky-500 focus:outline-none"
            />
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <select
              value={typeFilter}
              onChange={(e) => setTypeFilter(e.target.value as TypeFilter)}
              className="rounded-lg border border-slate-800 bg-slate-950 px-3 py-2 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
            >
              <option value="all">Semua Tipe</option>
              <option value="blocklist">Blocklist Eksternal</option>
              <option value="rule_pack">Rule Pack (Preset)</option>
            </select>

            <select
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value as StatusFilter)}
              className="rounded-lg border border-slate-800 bg-slate-950 px-3 py-2 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
            >
              <option value="all">Semua Status</option>
              <option value="installed">Terpasang</option>
              <option value="available">Belum Terpasang</option>
            </select>
          </div>
        </div>

        {/* Category Pills */}
        <div className="flex flex-wrap gap-1.5">
          <button
            onClick={() => setCategoryFilter('all')}
            className={`rounded-full border px-3 py-1 text-[11px] font-medium transition ${
              categoryFilter === 'all'
                ? 'border-sky-500/60 bg-sky-500/20 text-sky-200'
                : 'border-slate-800 bg-slate-950 text-slate-400 hover:text-slate-200'
            }`}
          >
            Semua Kategori
          </button>
          {Object.entries(CATEGORY_META).map(([key, meta]) => (
            <button
              key={key}
              onClick={() => setCategoryFilter(key)}
              className={`rounded-full border px-3 py-1 text-[11px] font-medium transition ${
                categoryFilter === key
                  ? meta.badgeClass
                  : 'border-slate-800 bg-slate-950 text-slate-400 hover:text-slate-200'
              }`}
            >
              {meta.label}
            </button>
          ))}
        </div>
      </div>

      {/* Pack Grid */}
      {loading ? (
        <div className="rounded-xl border border-slate-800 bg-slate-900/40 p-10 text-center text-sm text-slate-400">
          Memuat katalog Marketplace...
        </div>
      ) : filteredPacks.length === 0 ? (
        <div className="rounded-xl border border-slate-800 bg-slate-900/40 p-10 text-center text-sm text-slate-400">
          Tidak ada pack yang cocok dengan filter pencarian.
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {filteredPacks.map((pack) => {
            const catMeta = getCategoryMeta(pack.category);
            const isBusy = busyPackId === pack.id;
            const isExpanded = expandedPack === pack.id;

            return (
              <div
                key={pack.id}
                className={`flex flex-col justify-between rounded-xl border p-4 transition ${
                  pack.installed
                    ? 'border-emerald-500/35 bg-slate-900/80'
                    : 'border-slate-800 bg-slate-900/60 hover:border-slate-700'
                }`}
              >
                <div>
                  {/* Top Badges */}
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span
                        className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${catMeta.badgeClass}`}
                      >
                        {catMeta.label}
                      </span>
                      <span className="rounded-full border border-slate-700 bg-slate-800/80 px-2 py-0.5 text-[10px] text-slate-300">
                        {pack.type === 'blocklist'
                          ? 'Blocklist'
                          : `Rule Pack · ${pack.rule_type || 'custom'}`}
                      </span>
                    </div>
                    <span className="font-mono text-[11px] text-slate-400">v{pack.version}</span>
                  </div>

                  {/* Title & Author */}
                  <div className="mt-3">
                    <div className="flex items-center gap-1.5">
                      <h3 className="text-sm font-semibold text-white">{pack.name}</h3>
                      {pack.verified && (
                        <span title="Terverifikasi oleh Maintainer">
                          <BadgeCheck className="h-4 w-4 text-sky-400" />
                        </span>
                      )}
                    </div>
                    <p className="mt-0.5 text-[11px] text-slate-400">
                      oleh <span className="text-slate-300">@{pack.author}</span>
                      {pack.active_domain_count !== null && pack.active_domain_count > 0 && (
                        <>
                          {' · '}
                          <span className="text-slate-300">
                            {pack.active_domain_count.toLocaleString('id-ID')} domain
                          </span>
                        </>
                      )}
                    </p>
                  </div>

                  {/* Description */}
                  <p className="mt-2.5 text-xs leading-relaxed text-slate-300">
                    {pack.description}
                  </p>

                  {/* Tags */}
                  {pack.tags.length > 0 && (
                    <div className="mt-3 flex flex-wrap gap-1">
                      {pack.tags.slice(0, 6).map((tag) => (
                        <span
                          key={tag}
                          className="rounded bg-slate-800/90 px-1.5 py-0.5 text-[10px] text-slate-400"
                        >
                          #{tag}
                        </span>
                      ))}
                    </div>
                  )}

                  {/* Rule Pack Domain Preview */}
                  {pack.type === 'rule_pack' && pack.domains.length > 0 && (
                    <div className="mt-3">
                      <button
                        type="button"
                        onClick={() => setExpandedPack(isExpanded ? null : pack.id)}
                        className="inline-flex items-center gap-1 text-[11px] font-medium text-sky-400 hover:text-sky-300"
                      >
                        {isExpanded ? (
                          <>
                            <ChevronUp className="h-3.5 w-3.5" /> Sembunyikan daftar domain
                          </>
                        ) : (
                          <>
                            <ChevronDown className="h-3.5 w-3.5" /> Lihat {pack.domains.length} domain
                          </>
                        )}
                      </button>
                      {isExpanded && (
                        <div className="mt-2 max-h-32 overflow-y-auto rounded-lg border border-slate-800 bg-slate-950 p-2 font-mono text-[11px] text-slate-300">
                          {pack.domains.map((d) => (
                            <div key={d} className="truncate py-0.5">
                              {d}
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}

                  {/* Warnings / Status Notes */}
                  {pack.already_in_blocklists && !pack.installed && (
                    <p className="mt-2.5 rounded-lg border border-sky-500/30 bg-sky-500/10 px-2.5 py-1.5 text-[11px] text-sky-200">
                      URL sumber ini sudah ada di Blocklist bawaan. Pasang untuk mengelolanya lewat
                      Marketplace.
                    </p>
                  )}
                  {pack.last_error && (
                    <p className="mt-2.5 rounded-lg border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5 text-[11px] text-amber-200">
                      Error sinkronisasi terakhir: {pack.last_error}
                    </p>
                  )}
                </div>

                {/* Footer Actions */}
                <div className="mt-4 flex items-center justify-between gap-2 border-t border-slate-800/80 pt-3">
                  <div className="flex items-center gap-2">
                    {pack.homepage && (
                      <a
                        href={pack.homepage}
                        target="_blank"
                        rel="noreferrer"
                        className="inline-flex items-center gap-1 text-[11px] text-slate-400 hover:text-slate-200"
                      >
                        Sumber <ExternalLink className="h-3 w-3" />
                      </a>
                    )}
                  </div>

                  <div className="flex items-center gap-2">
                    {pack.installed ? (
                      <>
                        {pack.update_available ? (
                          <button
                            onClick={() => handleInstall(pack)}
                            disabled={isBusy}
                            className="inline-flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-medium text-slate-950 transition hover:bg-amber-400 disabled:opacity-50"
                          >
                            <Download className="h-3.5 w-3.5" />
                            {isBusy ? 'Memperbarui...' : `Update v${pack.version}`}
                          </button>
                        ) : (
                          <span className="inline-flex items-center gap-1 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1.5 text-[11px] font-medium text-emerald-300">
                            <CheckCircle2 className="h-3.5 w-3.5" />
                            Terpasang
                          </span>
                        )}
                        <button
                          onClick={() => handleUninstall(pack)}
                          disabled={isBusy}
                          title="Hapus Pack"
                          className="inline-flex items-center gap-1 rounded-lg border border-red-500/30 bg-red-500/10 px-2.5 py-1.5 text-xs text-red-300 transition hover:bg-red-500/20 disabled:opacity-50"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          {isBusy ? '...' : 'Hapus'}
                        </button>
                      </>
                    ) : (
                      <button
                        onClick={() => handleInstall(pack)}
                        disabled={isBusy}
                        className="inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-sky-500 disabled:opacity-50"
                      >
                        <Download className="h-3.5 w-3.5" />
                        {isBusy ? 'Memasang...' : 'Pasang'}
                      </button>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
