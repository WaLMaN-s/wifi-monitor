import React, { useState } from 'react';
import { Lock, Moon, Sun, User } from 'lucide-react';
import { WifiLogo } from '../components/WifiLogo';
import { api, setToken } from '../lib/api';
import { useTheme } from '../lib/theme';

interface LoginProps {
  onSuccess: (username: string) => void;
}

export const Login: React.FC<LoginProps> = ({ onSuccess }) => {
  const [username, setUsername] = useState('admin');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const { theme, toggleTheme } = useTheme();

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      const res = await api.login(username, password);
      setToken(res.token);
      onSuccess(res.username);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Login gagal');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="relative flex min-h-screen items-center justify-center bg-[#f6f8fa] p-4">
      <button
        type="button"
        onClick={toggleTheme}
        title={theme === 'dark' ? 'Ganti ke tema terang' : 'Ganti ke tema gelap'}
        className="absolute right-4 top-4 inline-flex items-center gap-1.5 rounded-md border border-[#d0d7de] bg-white px-2.5 py-1.5 text-xs font-medium text-[#1f2328] hover:bg-[#eff1f3]"
      >
        {theme === 'dark' ? (
          <Sun className="h-3.5 w-3.5 text-[#d29922]" />
        ) : (
          <Moon className="h-3.5 w-3.5 text-[#59636e]" />
        )}
        {theme === 'dark' ? 'Terang' : 'Gelap'}
      </button>
      <div className="w-full max-w-sm">
        <div className="mb-5 flex flex-col items-center text-center">
          <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-md border border-[#d0d7de] bg-white">
            <WifiLogo bars={4} connected className="h-6 w-6" />
          </div>
          <h1 className="text-lg font-semibold text-[#1f2328]">Monitor WiFi</h1>
          <p className="mt-0.5 text-xs text-[#59636e]">
            Masuk sebagai admin jaringan lokal
          </p>
        </div>

        <div className="rounded-md border border-[#d0d7de] bg-white p-5">
          {error && (
            <div className="mb-4 rounded-md border border-[#ff818266] bg-[#ffebe9] px-3 py-2 text-xs text-[#cf222e]">
              {error}
            </div>
          )}

          <form onSubmit={handleSubmit} className="space-y-3.5">
            <div>
              <label className="mb-1 block text-xs font-medium text-[#1f2328]">
                Username
              </label>
              <div className="relative">
                <User className="absolute left-3 top-2.5 h-4 w-4 text-[#59636e]" />
                <input
                  type="text"
                  required
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] py-1.5 pl-9 pr-3 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                />
              </div>
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-[#1f2328]">
                Password
              </label>
              <div className="relative">
                <Lock className="absolute left-3 top-2.5 h-4 w-4 text-[#59636e]" />
                <input
                  type="password"
                  required
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="Masukkan password admin"
                  className="w-full rounded-md border border-[#d0d7de] bg-[#f6f8fa] py-1.5 pl-9 pr-3 text-sm text-[#1f2328] outline-none focus:border-[#0969da] focus:bg-white"
                />
              </div>
            </div>

            <button
              type="submit"
              disabled={loading}
              className="w-full rounded-md bg-[#1f883d] py-2 text-sm font-medium text-white transition hover:bg-[#1a7f37] disabled:opacity-50"
            >
              {loading ? 'Memverifikasi...' : 'Masuk Dashboard'}
            </button>
          </form>
        </div>
      </div>
    </div>
  );
};
