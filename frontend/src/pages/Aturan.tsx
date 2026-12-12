import React, { useCallback, useEffect, useState } from 'react';
import { Download, Plus, RefreshCw, Send, Trash2 } from 'lucide-react';
import {
  CATEGORY_META,
  DeviceReportRow,
  RulesOverviewResponse,
  api,
  formatBytes,
  formatDateTime,
  getCategoryMeta,
} from '../lib/api';

type TabKey = 'categories' | 'domains' | 'blocklists' | 'report' | 'settings';

export const Aturan: React.FC<{ onSettingsUpdated?: () => void }> = ({
  onSettingsUpdated,
}) => {
  const [tab, setTab] = useState<TabKey>('categories');
  const [data, setData] = useState<RulesOverviewResponse | null>(null);
  const [reportDays, setReportDays] = useState(7);
  const [reportRows, setReportRows] = useState<DeviceReportRow[]>([]);
  const [feedback, setFeedback] = useState<string | null>(null);

  const [domPattern, setDomPattern] = useState('');
  const [domType, setDomType] = useState<'whitelist' | 'blacklist' | 'custom'>('whitelist');
  const [domCat, setDomCat] = useState('pornografi');
  const [domNote, setDomNote] = useState('');

  const [blName, setBlName] = useState('');
  const [blUrl, setBlUrl] = useState('');
  const [blCat, setBlCat] = useState('pornografi');
  const [refreshingBl, setRefreshingBl] = useState(false);

  const [settingsDraft, setSettingsDraft] = useState<Record<string, string>>({});
  const [curPw, setCurPw] = useState('');
  const [newPw, setNewPw] = useState('');

  const loadRules = useCallback(async () => {
    const res = await api.rules();
    setData(res);
    setSettingsDraft(res.settings);
  }, []);

  const loadReport = useCallback(async () => {
    const res = await api.report(reportDays);
    setReportRows(res.devices);
  }, [reportDays]);

  useEffect(() => {
    loadRules();
  }, [loadRules]);

  useEffect(() => {
    if (tab === 'report') {
      loadReport();
    }
  }, [tab, loadReport]);

  const showMsg = (msg: string) => {
    setFeedback(msg);
    window.setTimeout(() => setFeedback(null), 4000);
  };

  const toggleCategoryField = async (
    id: string,
    field: 'is_monitored' | 'notify_dashboard' | 'notify_telegram',
    val: boolean,
  ) => {
    await api.updateCategory(id, { [field]: val });
    await loadRules();
  };

  const addDomainRule = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.addDomainRule({
        pattern: domPattern,
        rule_type: domType,
        category: domType === 'whitelist' ? 'lainnya' : domCat,
        note: domNote || undefined,
      });
      setDomPattern('');
      setDomNote('');
      await loadRules();
      showMsg('Aturan domain berhasil ditambahkan.');
    } catch (err) {
      showMsg(err instanceof Error ? err.message : 'Gagal menambah aturan');
    }
  };

  const addBlocklist = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.addBlocklist({ name: blName, url: blUrl, category: blCat });
      setBlName('');
      setBlUrl('');
      await loadRules();
      showMsg('Sumber blocklist ditambahkan.');
    } catch (err) {
      showMsg(err instanceof Error ? err.message : 'Gagal menambah blocklist');
    }
  };

  const refreshBlocklists = async () => {
    setRefreshingBl(true);
    try {
      await api.refreshBlocklists();
      await loadRules();
      showMsg('Blocklist berhasil diperbarui.');
    } finally {
      setRefreshingBl(false);
    }
  };

  const saveSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.updateSettings(settingsDraft);
    await loadRules();
    onSettingsUpdated?.();
    showMsg('Pengaturan sistem disimpan.');
  };

  const testTelegram = async () => {
    try {
      const res = await api.testTelegram();
      showMsg(`Pesan tes Telegram terkirim ke ${res.sent_to} admin.`);
    } catch (err) {
      showMsg(err instanceof Error ? err.message : 'Tes Telegram gagal');
    }
  };

  const changePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.changePassword(curPw, newPw);
      setCurPw('');
      setNewPw('');
      showMsg('Password admin berhasil diperbarui.');
    } catch (err) {
      showMsg(err instanceof Error ? err.message : 'Gagal mengubah password');
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-[#1f2328]">Aturan, Laporan &amp; Pengaturan</h2>
          <p className="text-xs text-[#59636e]">
            Kelola kategori notifikasi, daftar putih/hitam, sumber blocklist, ekspor laporan, dan Telegram
          </p>
        </div>
        {feedback && (
          <span className="rounded-md border border-[#54aeff66] bg-[#ddf4ff] px-3 py-1.5 text-xs text-[#0969da]">
            {feedback}
          </span>
        )}
      </div>

      {/* GitHub-style underline tabs */}
      <div className="flex flex-wrap gap-1 border-b border-[#d0d7de] text-xs">
        {[
          { id: 'categories', label: 'Kategori & Notifikasi' },
          { id: 'domains', label: 'Daftar Putih & Hitam' },
          { id: 'blocklists', label: 'Sumber Blocklist' },
          { id: 'report', label: 'Laporan & Ekspor' },
          { id: 'settings', label: 'Pengaturan Sistem' },
        ].map((t) => (
          <button
            key={t.id}
            onClick={() => setTab(t.id as TabKey)}
            className={`border-b-2 px-3 py-2 font-medium transition ${
              tab === t.id
                ? 'border-[#fd8c73] font-semibold text-[#1f2328]'
                : 'border-transparent text-[#59636e] hover:border-[#d0d7de] hover:text-[#1f2328]'
            }`}
          >
            {t.label}
          </button>
        ))}
      </div>

      {!data ? (
        <div className="py-12 text-center text-sm text-[#59636e]">Memuat aturan...</div>
      ) : (
        <>
          {/* Tab 1: Kategori */}
          {tab === 'categories' && (
            <div className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
              <div className="overflow-x-auto">
                <table className="w-full text-left text-sm">
                  <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs font-semibold text-[#59636e]">
                    <tr>
                      <th className="px-4 py-2.5">Kategori</th>
                      <th className="px-4 py-2.5">Dipantau</th>
                      <th className="px-4 py-2.5">Pop-up Dashboard</th>
                      <th className="px-4 py-2.5">Notifikasi Telegram</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#d0d7de]">
                    {data.categories.map((cat) => {
                      const meta = getCategoryMeta(cat.id);
                      return (
                        <tr key={cat.id} className="hover:bg-[#f6f8fa]">
                          <td className="px-4 py-2.5">
                            <span
                              className={`rounded-full border px-2 py-0.5 text-xs font-medium ${meta.badgeClass}`}
                            >
                              {cat.display_name}
                            </span>
                          </td>
                          <td className="px-4 py-2.5">
                            <input
                              type="checkbox"
                              checked={cat.is_monitored === 1}
                              onChange={(e) =>
                                toggleCategoryField(cat.id, 'is_monitored', e.target.checked)
                              }
                            />
                          </td>
                          <td className="px-4 py-2.5">
                            <input
                              type="checkbox"
                              checked={cat.notify_dashboard === 1}
                              onChange={(e) =>
                                toggleCategoryField(cat.id, 'notify_dashboard', e.target.checked)
                              }
                            />
                          </td>
                          <td className="px-4 py-2.5">
                            <input
                              type="checkbox"
                              checked={cat.notify_telegram === 1}
                              onChange={(e) =>
                                toggleCategoryField(cat.id, 'notify_telegram', e.target.checked)
                              }
                            />
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {/* Tab 2: Whitelist/Blacklist */}
          {tab === 'domains' && (
            <div className="space-y-4">
              <form
                onSubmit={addDomainRule}
                className="grid grid-cols-1 gap-2.5 rounded-md border border-[#d0d7de] bg-white p-3.5 md:grid-cols-5"
              >
                <input
                  type="text"
                  required
                  value={domPattern}
                  onChange={(e) => setDomPattern(e.target.value)}
                  placeholder="Domain (mis: contoh.com)"
                  className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white md:col-span-2"
                />
                <select
                  value={domType}
                  onChange={(e) =>
                    setDomType(e.target.value as 'whitelist' | 'blacklist' | 'custom')
                  }
                  className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                >
                  <option value="whitelist">Daftar Putih (Aman)</option>
                  <option value="blacklist">Daftar Hitam (Kustom)</option>
                </select>
                {domType !== 'whitelist' ? (
                  <select
                    value={domCat}
                    onChange={(e) => setDomCat(e.target.value)}
                    className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                  >
                    {Object.entries(CATEGORY_META).map(([k, v]) => (
                      <option key={k} value={k}>
                        {v.label}
                      </option>
                    ))}
                  </select>
                ) : (
                  <input
                    type="text"
                    value={domNote}
                    onChange={(e) => setDomNote(e.target.value)}
                    placeholder="Catatan (opsional)"
                    className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                  />
                )}
                <button
                  type="submit"
                  className="inline-flex items-center justify-center gap-1.5 rounded-md bg-[#1f883d] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-[#1a7f37]"
                >
                  <Plus className="h-4 w-4" />
                  Tambah Aturan
                </button>
              </form>

              <div className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
                <table className="w-full text-left text-sm">
                  <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs font-semibold text-[#59636e]">
                    <tr>
                      <th className="px-4 py-2.5">Domain</th>
                      <th className="px-4 py-2.5">Tipe</th>
                      <th className="px-4 py-2.5">Kategori</th>
                      <th className="px-4 py-2.5">Catatan</th>
                      <th className="px-4 py-2.5 text-right">Hapus</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#d0d7de]">
                    {data.domain_rules.length === 0 ? (
                      <tr>
                        <td colSpan={5} className="px-4 py-8 text-center text-[#59636e]">
                          Belum ada aturan domain manual.
                        </td>
                      </tr>
                    ) : (
                      data.domain_rules.map((r) => (
                        <tr key={r.id} className="hover:bg-[#f6f8fa]">
                          <td className="px-4 py-2.5 font-mono text-xs text-[#1f2328]">
                            {r.pattern}
                          </td>
                          <td className="px-4 py-2.5 text-xs">
                            <span
                              className={`rounded-full border px-2 py-0.5 font-medium ${
                                r.rule_type === 'whitelist'
                                  ? 'border-[#4ac26b66] bg-[#dafbe1] text-[#116329]'
                                  : 'border-[#ff818266] bg-[#ffebe9] text-[#cf222e]'
                              }`}
                            >
                              {r.rule_type === 'whitelist' ? 'Daftar Putih' : 'Daftar Hitam'}
                            </span>
                          </td>
                          <td className="px-4 py-2.5 text-xs text-[#1f2328]">
                            {r.rule_type === 'whitelist'
                              ? 'Aman'
                              : getCategoryMeta(r.category).label}
                          </td>
                          <td className="px-4 py-2.5 text-xs text-[#59636e]">
                            {r.note || '-'}
                          </td>
                          <td className="px-4 py-2.5 text-right">
                            <button
                              onClick={async () => {
                                await api.deleteDomainRule(r.id);
                                loadRules();
                              }}
                              className="rounded-md p-1 text-[#59636e] hover:bg-[#ffebe9] hover:text-[#cf222e]"
                            >
                              <Trash2 className="h-4 w-4" />
                            </button>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {/* Tab 3: Blocklists */}
          {tab === 'blocklists' && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-md border border-[#d0d7de] bg-white p-3.5 text-xs text-[#59636e]">
                <div>
                  Domain aktif di classifier:{' '}
                  <strong className="font-mono text-[#1f2328]">
                    {data.classifier_stats.blocklist_domains_count.toLocaleString('id-ID')}
                  </strong>{' '}
                  domain • Kata kunci:{' '}
                  <strong className="font-mono text-[#1f2328]">
                    {data.classifier_stats.keywords_count}
                  </strong>
                </div>
                <button
                  onClick={refreshBlocklists}
                  disabled={refreshingBl}
                  className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#eff1f3] disabled:opacity-50"
                >
                  <RefreshCw className={`h-3.5 w-3.5 ${refreshingBl ? 'animate-spin' : ''}`} />
                  {refreshingBl ? 'Memperbarui...' : 'Perbarui Daftar Sekarang'}
                </button>
              </div>

              <form
                onSubmit={addBlocklist}
                className="grid grid-cols-1 gap-2.5 rounded-md border border-[#d0d7de] bg-white p-3.5 md:grid-cols-5"
              >
                <input
                  type="text"
                  required
                  value={blName}
                  onChange={(e) => setBlName(e.target.value)}
                  placeholder="Nama sumber"
                  className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                />
                <input
                  type="url"
                  required
                  value={blUrl}
                  onChange={(e) => setBlUrl(e.target.value)}
                  placeholder="https://..."
                  className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white md:col-span-2"
                />
                <select
                  value={blCat}
                  onChange={(e) => setBlCat(e.target.value)}
                  className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                >
                  <option value="pornografi">Pornografi</option>
                  <option value="judi_online">Judi Online</option>
                  <option value="malware_phishing">Malware &amp; Phishing</option>
                  <option value="sosmed">Media Sosial</option>
                  <option value="game">Game</option>
                  <option value="streaming">Streaming</option>
                </select>
                <button
                  type="submit"
                  className="rounded-md bg-[#1f883d] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-[#1a7f37]"
                >
                  Tambah Sumber
                </button>
              </form>

              <div className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
                <table className="w-full text-left text-sm">
                  <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs font-semibold text-[#59636e]">
                    <tr>
                      <th className="px-4 py-2.5">Aktif</th>
                      <th className="px-4 py-2.5">Sumber</th>
                      <th className="px-4 py-2.5">Kategori</th>
                      <th className="px-4 py-2.5">Jumlah Domain</th>
                      <th className="px-4 py-2.5">Terakhir Update</th>
                      <th className="px-4 py-2.5 text-right">Hapus</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#d0d7de]">
                    {data.blocklist_sources.map((src) => (
                      <tr key={src.id} className="hover:bg-[#f6f8fa]">
                        <td className="px-4 py-2.5">
                          <input
                            type="checkbox"
                            checked={src.enabled === 1}
                            onChange={async (e) => {
                              await api.toggleBlocklist(src.id, e.target.checked);
                              loadRules();
                            }}
                          />
                        </td>
                        <td className="px-4 py-2.5">
                          <div className="font-medium text-[#1f2328]">{src.name}</div>
                          <div className="max-w-xs truncate font-mono text-[11px] text-[#59636e]">
                            {src.url}
                          </div>
                          {src.last_error && (
                            <div className="text-xs text-[#cf222e]">Error: {src.last_error}</div>
                          )}
                        </td>
                        <td className="px-4 py-2.5 text-xs text-[#1f2328]">
                          {getCategoryMeta(src.category).label}
                        </td>
                        <td className="px-4 py-2.5 font-mono text-xs text-[#1f2328]">
                          {src.domain_count.toLocaleString('id-ID')}
                        </td>
                        <td className="px-4 py-2.5 font-mono text-xs text-[#59636e]">
                          {formatDateTime(src.last_updated)}
                        </td>
                        <td className="px-4 py-2.5 text-right">
                          <button
                            onClick={async () => {
                              await api.deleteBlocklist(src.id);
                              loadRules();
                            }}
                            className="rounded-md p-1 text-[#59636e] hover:bg-[#ffebe9] hover:text-[#cf222e]"
                          >
                            <Trash2 className="h-4 w-4" />
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {/* Tab 4: Laporan & Ekspor */}
          {tab === 'report' && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex gap-1 rounded-md border border-[#d0d7de] bg-white p-0.5 text-xs">
                  {[1, 7, 30].map((d) => (
                    <button
                      key={d}
                      onClick={() => setReportDays(d)}
                      className={`rounded px-3 py-1 ${
                        reportDays === d
                          ? 'bg-[#eff1f3] font-semibold text-[#1f2328]'
                          : 'text-[#59636e] hover:text-[#1f2328]'
                      }`}
                    >
                      {d === 1 ? 'Hari Ini (24j)' : `${d} Hari Terakhir`}
                    </button>
                  ))}
                </div>

                <button
                  onClick={() => api.downloadCsv({ days: reportDays })}
                  className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#f6f8fa]"
                >
                  <Download className="h-3.5 w-3.5 text-[#59636e]" />
                  Ekspor Log CSV
                </button>
              </div>

              <div className="overflow-hidden rounded-md border border-[#d0d7de] bg-white">
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-sm">
                    <thead className="border-b border-[#d0d7de] bg-[#f6f8fa] text-xs font-semibold text-[#59636e]">
                      <tr>
                        <th className="px-4 py-2.5">Perangkat</th>
                        <th className="px-4 py-2.5">Total Query</th>
                        <th className="px-4 py-2.5">Pornografi</th>
                        <th className="px-4 py-2.5">Judol</th>
                        <th className="px-4 py-2.5">Malware</th>
                        <th className="px-4 py-2.5">Sosmed</th>
                        <th className="px-4 py-2.5">Game</th>
                        <th className="px-4 py-2.5">Streaming</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-[#d0d7de]">
                      {reportRows.map((row) => (
                        <tr key={row.device_id} className="hover:bg-[#f6f8fa]">
                          <td className="px-4 py-2.5">
                            <div className="font-medium text-[#1f2328]">
                              {row.device_name || 'Belum diberi nama'}
                            </div>
                            <div className="font-mono text-xs text-[#59636e]">{row.last_ip}</div>
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs font-semibold text-[#1f2328]">
                            {row.total_queries}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-[#cf222e]">
                            {row.pornografi_hits}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-[#bc4c00]">
                            {row.judol_hits}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-[#a40e26]">
                            {row.malware_hits}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-[#0969da]">
                            {row.sosmed_hits}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-[#8250df]">
                            {row.game_hits}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-xs text-[#1a7f37]">
                            {row.streaming_hits}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            </div>
          )}

          {/* Tab 5: Pengaturan */}
          {tab === 'settings' && (
            <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
              <form
                onSubmit={saveSettings}
                className="space-y-4 rounded-md border border-[#d0d7de] bg-white p-5"
              >
                <h3 className="text-sm font-semibold text-[#1f2328]">
                  Pengaturan Pemantauan, Notifikasi &amp; Telegram
                </h3>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[#59636e]">
                      Retensi Data (Hari)
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={365}
                      value={settingsDraft.retention_days || '30'}
                      onChange={(e) =>
                        setSettingsDraft({ ...settingsDraft, retention_days: e.target.value })
                      }
                      className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[#59636e]">
                      Jeda Dedup Alert (Menit)
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={120}
                      value={settingsDraft.alert_dedup_minutes || '10'}
                      onChange={(e) =>
                        setSettingsDraft({
                          ...settingsDraft,
                          alert_dedup_minutes: e.target.value,
                        })
                      }
                      className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[#59636e]">
                      Batas Waktu Offline (Menit)
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={120}
                      value={settingsDraft.device_offline_minutes || '2'}
                      onChange={(e) =>
                        setSettingsDraft({
                          ...settingsDraft,
                          device_offline_minutes: e.target.value,
                        })
                      }
                      className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                    />
                  </div>
                </div>

                <div>
                  <label className="mb-1 block text-xs font-medium text-[#59636e]">
                    Chat ID Admin Telegram (pisahkan koma)
                  </label>
                  <input
                    type="text"
                    value={settingsDraft.telegram_admin_chat_ids || ''}
                    onChange={(e) =>
                      setSettingsDraft({
                        ...settingsDraft,
                        telegram_admin_chat_ids: e.target.value,
                      })
                    }
                    placeholder="Contoh: 123456789,987654321"
                    className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                  />
                  <p className="mt-1 text-[11px] text-[#59636e]">
                    Token Bot Telegram:{' '}
                    {data.telegram_configured ? 'Terpasang di .env' : 'Belum diisi di .env'}
                  </p>
                </div>

                <div className="space-y-2 text-xs text-[#1f2328]">
                  {[
                    { key: 'telegram_enabled', label: 'Aktifkan notifikasi Telegram' },
                    { key: 'sound_enabled', label: 'Putar suara singkat saat ada alert baru' },
                    {
                      key: 'tab_flash_enabled',
                      label: 'Kedipkan judul tab browser saat ada alert baru',
                    },
                    { key: 'alert_on_new_device', label: 'Kirim alert jika ada perangkat baru' },
                    {
                      key: 'alert_on_device_online',
                      label: 'Kirim notifikasi saat perangkat terhubung ke WiFi',
                    },
                    {
                      key: 'alert_on_device_offline',
                      label: 'Kirim notifikasi saat perangkat terputus dari WiFi',
                    },
                    {
                      key: 'alert_on_randomized_mac',
                      label: 'Peringatan jika perangkat memakai MAC acak',
                    },
                    {
                      key: 'alert_on_bypass',
                      label: 'Deteksi domain DoH / Private Relay (bypass)',
                    },
                    {
                      key: 'alert_on_server_health',
                      label: 'Peringatan jika RAM/Disk/Suhu tinggi atau layanan server mati',
                    },
                  ].map((item) => (
                    <label key={item.key} className="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={settingsDraft[item.key] !== 'false'}
                        onChange={(e) =>
                          setSettingsDraft({
                            ...settingsDraft,
                            [item.key]: e.target.checked ? 'true' : 'false',
                          })
                        }
                      />
                      {item.label}
                    </label>
                  ))}
                </div>

                <div className="flex flex-wrap gap-2 pt-2">
                  <button
                    type="submit"
                    className="rounded-md bg-[#1f883d] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-[#1a7f37]"
                  >
                    Simpan Pengaturan
                  </button>
                  <button
                    type="button"
                    onClick={testTelegram}
                    className="inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#eff1f3]"
                  >
                    <Send className="h-3.5 w-3.5 text-[#59636e]" />
                    Kirim Tes Telegram
                  </button>
                </div>
              </form>

              <div className="space-y-5 self-start">
                <form
                  onSubmit={changePassword}
                  className="space-y-3.5 rounded-md border border-[#d0d7de] bg-white p-5"
                >
                  <h3 className="text-sm font-semibold text-[#1f2328]">Ganti Password Admin</h3>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[#59636e]">
                      Password Saat Ini
                    </label>
                    <input
                      type="password"
                      required
                      value={curPw}
                      onChange={(e) => setCurPw(e.target.value)}
                      className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[#59636e]">
                      Password Baru (min. 8 karakter)
                    </label>
                    <input
                      type="password"
                      required
                      minLength={8}
                      value={newPw}
                      onChange={(e) => setNewPw(e.target.value)}
                      className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-2.5 py-1.5 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                    />
                  </div>
                  <button
                    type="submit"
                    className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-3.5 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#eff1f3]"
                  >
                    Perbarui Password
                  </button>
                </form>

                <div className="space-y-3 rounded-md border border-[#d0d7de] bg-white p-5">
                  <h3 className="text-sm font-semibold text-[#1f2328]">
                    Pembersihan Log Semua Perangkat
                  </h3>
                  <p className="text-xs text-[#59636e]">
                    Hapus log DNS lama sekaligus untuk menghemat penyimpanan dan menjaga performa server.
                  </p>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={async () => {
                        if (!window.confirm('Hapus semua log DNS lebih lama dari 30 hari?')) return;
                        const res = await api.clearAllHistory({
                          older_than_days: 30,
                          include_alerts: false,
                        });
                        showMsg(
                          `Dihapus ${res.deleted_events} log (>30 hari). DB: ${formatBytes(res.db_size_bytes)}.`,
                        );
                      }}
                      className="rounded-md border border-[#d0d7de] bg-[#f6f8fa] px-3 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#eff1f3]"
                    >
                      Hapus Log &gt; 30 Hari
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        if (!window.confirm('Hapus semua log DNS lebih lama dari 7 hari?')) return;
                        const res = await api.clearAllHistory({
                          older_than_days: 7,
                          include_alerts: false,
                        });
                        showMsg(
                          `Dihapus ${res.deleted_events} log (>7 hari). DB: ${formatBytes(res.db_size_bytes)}.`,
                        );
                      }}
                      className="rounded-md border border-[#d4a72c66] bg-[#fff8c5] px-3 py-1.5 text-xs font-medium text-[#9a6700] hover:bg-[#fae17d]"
                    >
                      Hapus Log &gt; 7 Hari
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        if (!window.confirm('Hapus SEMUA log DNS dari semua perangkat?')) return;
                        const res = await api.clearAllHistory({ include_alerts: false });
                        showMsg(
                          `Semua log dihapus (${res.deleted_events} baris). DB: ${formatBytes(res.db_size_bytes)}.`,
                        );
                      }}
                      className="rounded-md border border-[#ff818266] bg-[#ffebe9] px-3 py-1.5 text-xs font-medium text-[#cf222e] hover:bg-[#ffd8d3]"
                    >
                      Hapus Semua Log DNS
                    </button>
                  </div>
                </div>
              </div>
            </div>
          )}
        </>
      )}
    </div>
  );
};
