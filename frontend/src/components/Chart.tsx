import React from 'react';
import { CategoryStat, HourlyStat, getCategoryMeta } from '../lib/api';

interface HourlyChartProps {
  data: HourlyStat[];
  height?: number;
}

export const HourlyChart: React.FC<HourlyChartProps> = ({ data, height = 176 }) => {
  const maxVal = Math.max(1, ...data.map((d) => d.total));

  return (
    <div className="w-full">
      <div
        className="flex items-end gap-1 border-b border-[#d0d7de] pt-4"
        style={{ height: `${height}px` }}
      >
        {data.map((item) => {
          const totalPct = Math.round((item.total / maxVal) * 100);
          const violPct = item.total > 0 ? Math.round((item.violations / maxVal) * 100) : 0;

          return (
            <div
              key={item.hour}
              className="group relative flex h-full flex-1 flex-col items-center justify-end"
            >
              <div className="pointer-events-none absolute -top-8 z-10 hidden whitespace-nowrap rounded-md border border-[#d0d7de] bg-[#1f2328] px-2 py-1 text-[11px] text-white shadow-sm group-hover:block">
                {item.hour}: {item.total} query ({item.violations} pelanggaran)
              </div>
              <div
                className="relative flex w-full max-w-[18px] flex-col justify-end overflow-hidden rounded-t-sm bg-[#eff1f3]"
                style={{ height: '100%' }}
              >
                <div
                  className="w-full bg-[#0969da] transition-all group-hover:bg-[#0550ae]"
                  style={{ height: `${totalPct}%` }}
                />
                {violPct > 0 && (
                  <div
                    className="absolute bottom-0 left-0 right-0 bg-[#cf222e]"
                    style={{ height: `${Math.min(100, Math.max(4, violPct))}%` }}
                  />
                )}
              </div>
            </div>
          );
        })}
      </div>
      <div className="mt-1.5 flex justify-between font-mono text-[10px] text-[#59636e]">
        <span>{data[0]?.hour ?? '00:00'}</span>
        <span>{data[Math.floor(data.length / 2)]?.hour ?? '12:00'}</span>
        <span>{data[data.length - 1]?.hour ?? '23:00'}</span>
      </div>
      <div className="mt-2.5 flex items-center gap-4 text-xs text-[#59636e]">
        <span className="flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-xs bg-[#0969da]" />
          Semua Query
        </span>
        <span className="flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-xs bg-[#cf222e]" />
          Pelanggaran
        </span>
      </div>
    </div>
  );
};

interface CategoryBarChartProps {
  data: CategoryStat[];
  selectedCategory?: string;
  onSelectCategory?: (category: string) => void;
}

export const CategoryChart: React.FC<CategoryBarChartProps> = ({
  data,
  selectedCategory,
  onSelectCategory,
}) => {
  const total = Math.max(
    1,
    data.reduce((acc, item) => acc + item.count, 0),
  );

  if (data.length === 0) {
    return (
      <p className="py-8 text-center text-sm text-[#59636e]">
        Belum ada data kategori pada rentang ini.
      </p>
    );
  }

  return (
    <div className="space-y-1.5">
      {data.map((item) => {
        const meta = getCategoryMeta(item.category);
        const pct = Math.round((item.count / total) * 100);
        const isSelected = selectedCategory === item.category;

        if (onSelectCategory) {
          return (
            <button
              key={item.category}
              type="button"
              onClick={() => onSelectCategory(item.category)}
              className={`block w-full space-y-1 rounded-md border px-2.5 py-2 text-left transition ${
                isSelected
                  ? 'border-[#0969da] bg-[#ddf4ff]/50'
                  : 'border-transparent hover:border-[#d0d7de] hover:bg-[#f6f8fa]'
              }`}
            >
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium text-[#1f2328]">{meta.label}</span>
                <span className="font-mono text-[#59636e]">
                  {item.count.toLocaleString('id-ID')} ({pct}%)
                </span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#eff1f3]">
                <div
                  className="h-full rounded-full transition-all"
                  style={{ width: `${Math.max(2, pct)}%`, backgroundColor: meta.barColor }}
                />
              </div>
            </button>
          );
        }

        return (
          <div key={item.category} className="space-y-1 py-0.5">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-[#1f2328]">{meta.label}</span>
              <span className="font-mono text-[#59636e]">
                {item.count.toLocaleString('id-ID')} ({pct}%)
              </span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#eff1f3]">
              <div
                className="h-full rounded-full transition-all"
                style={{ width: `${Math.max(2, pct)}%`, backgroundColor: meta.barColor }}
              />
            </div>
          </div>
        );
      })}
      {onSelectCategory && (
        <p className="pt-1 text-[11px] text-[#59636e]">
          Klik kategori untuk langsung melihat riwayat terbarunya.
        </p>
      )}
    </div>
  );
};
