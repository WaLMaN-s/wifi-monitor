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

  const [search, setSearch] = useState('');
  const [categoryFilter, setCategoryFilter] = useState<string>('all');
  const [typeFilter, setTypeFilter] = useState<TypeFilter>('all');
  const [statusFilter, setStatusFilter] = useState<StatusFilter>('all');
  const [expandedPack, setExpandedPack] = useState<string | null>(null);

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
    <div className="space-y-4">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-3 border-b border-[#d0d7de] pb-3.5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-md border border-[#d0d7de] bg-white text-[#1f2328]">
            <Store className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-lg font-semibold text-[#1f2328]">
              Marketplace Blocklist &amp; Rule Pack
            </h2>
            <p className="text-xs text-[#59636e]">
              Pasang paket blocklist &amp; aturan komunitas 1-klik, dikelola otomatis oleh GitHub Marketplace Bot
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={handleSync}
            disabled={syncing || loading}
            className="inline-flex items-center gap-1.5 rounded-md bg-[#1f883d] px-3 py-1.5 text-xs font-medium text-white transition hover:bg-[#1a7f37] disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${syncing ? 'animate-spin' : ''}`} />
            {syncing ? 'Menyinkronkan...' : 'Sync dari GitHub'}
          </button>

          <a
            href={submitPackUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] transition hover:bg-[#f6f8fa]"
          >
            <GitBranch className="h-3.5 w-3.5 text-[#59636e]" />
            Submit Pack
            <ExternalLink className="h-3 w-3 text-[#59636e]" />
          </a>

          <button
            onClick={() => setShowSettings((v) => !v)}
            className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] transition hover:bg-[#f6f8fa]"
          >
            <Settings2 className="h-3.5 w-3.5 text-[#59636e]" />
            Registry
          </button>
        </div>
      </div>

      {/* Feedback Banner */}
      {feedback && (
        <div
          className={`flex items-center gap-2 rounded-md border px-3.5 py-2.5 text-xs ${
            feedback.kind === 'ok'
              ? 'border-[#4ac26b66] bg-[#dafbe1] text-[#116329]'
              : feedback.kind === 'warn'
                ? 'border-[#d4a72c66] bg-[#fff8c5] text-[#9a6700]'
                : 'border-[#ff818266] bg-[#ffebe9] text-[#cf222e]'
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
          className="space-y-3 rounded-md border border-[#d0d7de] bg-white p-4"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-semibold text-[#1f2328]">
              Sumber Registry GitHub Marketplace
            </h3>
            <span className="text-[11px] text-[#59636e]">
              Kosongkan lalu simpan untuk kembali ke default
            </span>
          </div>
          <div className="flex flex-col gap-2 sm:flex-row">
            <input
              type="url"
              value={registryInput}
              onChange={(e) => setRegistryInput(e.target.value)}
              placeholder="https://raw.githubusercontent.com/<user>/<repo>/main/marketplace/index.json"
              className="flex-1 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-3 py-1.5 font-mono text-xs text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
            />
            <button
              type="submit"
              disabled={savingSettings}
              className="rounded-md bg-[#1f883d] px-4 py-1.5 text-xs font-medium text-white hover:bg-[#1a7f37] disabled:opacity-50"
            >
              {savingSettings ? 'Menyimpan...' : 'Simpan URL'}
            </button>
          </div>
        </form>
      )}

      {/* Summary Strip */}
      {catalog && (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <div className="rounded-md border border-[#d0d7de] bg-white p-4">
            <div className="flex items-center justify-between text-xs text-[#59636e]">
              <span>Status Katalog GitHub</span>
              <Globe className="h-4 w-4 text-[#0969da]" />
            </div>
            <div className="mt-1.5 flex items-center gap-2">
              <span
                className={`h-2 w-2 rounded-full ${
                  catalog.source === 'remote' ? 'bg-[#1a7f37]' : 'bg-[#bf8700]'
                }`}
              />
              <span className="text-sm font-semibold text-[#1f2328]">
                {catalog.source === 'remote' ? 'Terhubung ke GitHub' : 'Katalog Lokal (Fallback)'}
              </span>
            </div>
            <p className="mt-1 truncate font-mono text-[11px] text-[#59636e]">
              {catalog.remote_error
                ? catalog.remote_error
                : `Diperbarui: ${formatDateTime(catalog.generated_at)}`}
            </p>
          </div>

          <div className="rounded-md border border-[#d0d7de] bg-white p-4">
            <div className="flex items-center justify-between text-xs text-[#59636e]">
              <span>Total Pack Tersedia</span>
              <Package className="h-4 w-4 text-[#8250df]" />
            </div>
            <div className="mt-1.5 font-mono text-2xl font-semibold text-[#1f2328]">
              {catalog.packs.length}
            </div>
            <p className="mt-0.5 text-[11px] text-[#59636e]">Blocklist &amp; Rule Pack terkurasi</p>
          </div>

          <div className="rounded-md border border-[#d0d7de] bg-white p-4">
            <div className="flex items-center justify-between text-xs text-[#59636e]">
              <span>Pack Terpasang</span>
              <ShieldCheck className="h-4 w-4 text-[#1a7f37]" />
            </div>
            <div className="mt-1.5 font-mono text-2xl font-semibold text-[#1a7f37]">
              {catalog.installed_count}
            </div>
            <p className="mt-0.5 text-[11px] text-[#59636e]">Aktif di mesin klasifikasi DNS</p>
          </div>

          <div className="rounded-md border border-[#d0d7de] bg-white p-4">
            <div className="flex items-center justify-between text-xs text-[#59636e]">
              <span>Pembaruan Tersedia</span>
              <Sparkles className="h-4 w-4 text-[#9a6700]" />
            </div>
            <div className="mt-1.5 font-mono text-2xl font-semibold text-[#9a6700]">
              {catalog.updates_available}
            </div>
            <p className="mt-0.5 text-[11px] text-[#59636e]">
              {catalog.updates_available > 0
                ? 'Klik Sync dari GitHub untuk update'
                : 'Semua pack sudah versi terbaru'}
            </p>
          </div>
        </div>
      )}

      {/* Search & Filter Toolbar */}
      <div className="flex flex-col gap-3 rounded-md border border-[#d0d7de] bg-white p-3.5">
        <div className="flex flex-col gap-2.5 md:flex-row md:items-center">
          <div className="relative flex-1">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-4 w-4 text-[#59636e]" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Cari pack judol, pornografi, anti-bypass, whitelist, author..."
              className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] py-1.5 pl-8 pr-3 text-xs text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
            />
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <select
              value={typeFilter}
              onChange={(e) => setTypeFilter(e.target.value as TypeFilter)}
              className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-xs text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
            >
              <option value="all">Semua Tipe</option>
              <option value="blocklist">Blocklist Eksternal</option>
              <option value="rule_pack">Rule Pack (Preset)</option>
            </select>

            <select
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value as StatusFilter)}
              className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-xs text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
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
            className={`rounded-full border px-2.5 py-0.5 text-xs font-medium transition ${
              categoryFilter === 'all'
                ? 'border-[#0969da] bg-[#ddf4ff] text-[#0969da]'
                : 'border-[#d0d7de] bg-white text-[#59636e] hover:text-[#1f2328]'
            }`}
          >
            Semua Kategori
          </button>
          {Object.entries(CATEGORY_META).map(([key, meta]) => (
            <button
              key={key}
              onClick={() => setCategoryFilter(key)}
              className={`rounded-full border px-2.5 py-0.5 text-xs font-medium transition ${
                categoryFilter === key
                  ? `${meta.badgeClass} ring-1 ring-[#1f2328]/30`
                  : 'border-[#d0d7de] bg-white text-[#59636e] hover:text-[#1f2328]'
              }`}
            >
              {meta.label}
            </button>
          ))}
        </div>
      </div>

      {/* Pack Grid */}
      {loading ? (
        <div className="rounded-md border border-[#d0d7de] bg-white p-10 text-center text-sm text-[#59636e]">
          Memuat katalog Marketplace...
        </div>
      ) : filteredPacks.length === 0 ? (
        <div className="rounded-md border border-[#d0d7de] bg-white p-10 text-center text-sm text-[#59636e]">
          Tidak ada pack yang cocok dengan filter pencarian.
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-3">
          {filteredPacks.map((pack) => {
            const catMeta = getCategoryMeta(pack.category);
            const isBusy = busyPackId === pack.id;
            const isExpanded = expandedPack === pack.id;

            return (
              <div
                key={pack.id}
                className={`flex flex-col justify-between rounded-md border bg-white p-4 transition ${
                  pack.installed
                    ? 'border-[#4ac26b]'
                    : 'border-[#d0d7de] hover:border-[#8c959f]'
                }`}
              >
                <div>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span
                        className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${catMeta.badgeClass}`}
                      >
                        {catMeta.label}
                      </span>
                      <span className="rounded-full border border-[#d0d7de] bg-[#f6f8fa] px-2 py-0.5 text-[10px] text-[#59636e]">
                        {pack.type === 'blocklist'
                          ? 'Blocklist'
                          : `Rule Pack · ${pack.rule_type || 'custom'}`}
                      </span>
                    </div>
                    <span className="font-mono text-[11px] text-[#59636e]">v{pack.version}</span>
                  </div>

                  <div className="mt-2.5">
                    <div className="flex items-center gap-1.5">
                      <h3 className="text-sm font-semibold text-[#1f2328]">{pack.name}</h3>
                      {pack.verified && (
                        <span title="Terverifikasi oleh Maintainer">
                          <BadgeCheck className="h-4 w-4 text-[#0969da]" />
                        </span>
                      )}
                    </div>
                    <p className="mt-0.5 text-[11px] text-[#59636e]">
                      oleh <span className="font-medium text-[#1f2328]">@{pack.author}</span>
                      {pack.active_domain_count !== null && pack.active_domain_count > 0 && (
                        <>
                          {' · '}
                          <span className="font-mono text-[#1f2328]">
                            {pack.active_domain_count.toLocaleString('id-ID')} domain
                          </span>
                        </>
                      )}
                    </p>
                  </div>

                  <p className="mt-2 text-xs leading-relaxed text-[#59636e]">
                    {pack.description}
                  </p>

                  {pack.tags.length > 0 && (
                    <div className="mt-2.5 flex flex-wrap gap-1">
                      {pack.tags.slice(0, 6).map((tag) => (
                        <span
                          key={tag}
                          className="rounded-full border border-[#d0d7de] bg-[#f6f8fa] px-2 py-0.5 font-mono text-[10px] text-[#59636e]"
                        >
                          #{tag}
                        </span>
                      ))}
                    </div>
                  )}

                  {pack.type === 'rule_pack' && pack.domains.length > 0 && (
                    <div className="mt-2.5">
                      <button
                        type="button"
                        onClick={() => setExpandedPack(isExpanded ? null : pack.id)}
                        className="inline-flex items-center gap-1 text-[11px] font-medium text-[#0969da] hover:underline"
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
                        <div className="mt-1.5 max-h-32 overflow-y-auto rounded-md border border-[#d0d7de] bg-[#f6f8fa] p-2 font-mono text-[11px] text-[#1f2328]">
                          {pack.domains.map((d) => (
                            <div key={d} className="truncate py-0.5">
                              {d}
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}

                  {pack.already_in_blocklists && !pack.installed && (
                    <p className="mt-2.5 rounded-md border border-[#54aeff66] bg-[#ddf4ff] px-2.5 py-1.5 text-[11px] text-[#0969da]">
                      URL sumber ini sudah ada di Blocklist bawaan. Pasang untuk mengelolanya lewat Marketplace.
                    </p>
                  )}
                  {pack.last_error && (
                    <p className="mt-2.5 rounded-md border border-[#d4a72c66] bg-[#fff8c5] px-2.5 py-1.5 text-[11px] text-[#9a6700]">
                      Error sinkronisasi terakhir: {pack.last_error}
                    </p>
                  )}
                </div>

                {/* Footer Actions */}
                <div className="mt-3.5 flex items-center justify-between gap-2 border-t border-[#d0d7de] pt-3">
                  <div>
                    {pack.homepage && (
                      <a
                        href={pack.homepage}
                        target="_blank"
                        rel="noreferrer"
                        className="inline-flex items-center gap-1 text-[11px] text-[#0969da] hover:underline"
                      >
                        Sumber <ExternalLink className="h-3 w-3" />
                      </a>
                    )}
                  </div>

                  <div className="flex items-center gap-1.5">
                    {pack.installed ? (
                      <>
                        {pack.update_available ? (
                          <button
                            onClick={() => handleInstall(pack)}
                            disabled={isBusy}
                            className="inline-flex items-center gap-1.5 rounded-md border border-[#d4a72c] bg-[#fff8c5] px-2.5 py-1 text-xs font-medium text-[#9a6700] hover:bg-[#fae17d] disabled:opacity-50"
                          >
                            <Download className="h-3.5 w-3.5" />
                            {isBusy ? 'Memperbarui...' : `Update v${pack.version}`}
                          </button>
                        ) : (
                          <span className="inline-flex items-center gap-1 rounded-md border border-[#4ac26b66] bg-[#dafbe1] px-2 py-1 text-[11px] font-medium text-[#116329]">
                            <CheckCircle2 className="h-3.5 w-3.5" />
                            Terpasang
                          </span>
                        )}
                        <button
                          onClick={() => handleUninstall(pack)}
                          disabled={isBusy}
                          title="Hapus Pack"
                          className="inline-flex items-center gap-1 rounded-md border border-[#ff818266] bg-[#ffebe9] px-2.5 py-1 text-xs font-medium text-[#cf222e] hover:bg-[#ffd8d3] disabled:opacity-50"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          {isBusy ? '...' : 'Hapus'}
                        </button>
                      </>
                    ) : (
                      <button
                        onClick={() => handleInstall(pack)}
                        disabled={isBusy}
                        className="inline-flex items-center gap-1.5 rounded-md bg-[#1f883d] px-3 py-1 text-xs font-medium text-white hover:bg-[#1a7f37] disabled:opacity-50"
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
