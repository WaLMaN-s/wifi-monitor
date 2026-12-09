import React from 'react';
import { CategoryStat, HourlyStat, getCategoryMeta } from '../lib/api';

interface HourlyChartProps {
  data: HourlyStat[];
  height?: number;
}

export const HourlyChart: React.FC<HourlyChartProps> = ({ data, height = 180 }) => {
  const maxVal = Math.max(1, ...data.map((d) => d.total));

  return (
    <div className="w-full">
      <div
        className="flex items-end gap-1 pt-4"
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
              <div className="pointer-events-none absolute -top-8 z-10 hidden whitespace-nowrap rounded bg-slate-800 px-2 py-1 text-[11px] text-slate-100 shadow-lg group-hover:block">
                {item.hour}: {item.total} query ({item.violations} pelanggaran)
              </div>
              <div className="relative flex w-full max-w-[18px] flex-col justify-end overflow-hidden rounded-t bg-slate-800/70" style={{ height: '100%' }}>
                <div
                  className="w-full bg-sky-500/80 transition-all group-hover:bg-sky-400"
                  style={{ height: `${totalPct}%` }}
                />
                {violPct > 0 && (
                  <div
                    className="absolute bottom-0 left-0 right-0 bg-red-500"
                    style={{ height: `${Math.min(100, Math.max(4, violPct))}%` }}
                  />
                )}
              </div>
            </div>
          );
        })}
      </div>
      <div className="mt-1.5 flex justify-between text-[10px] text-slate-500">
        <span>{data[0]?.hour ?? '00:00'}</span>
        <span>{data[Math.floor(data.length / 2)]?.hour ?? '12:00'}</span>
        <span>{data[data.length - 1]?.hour ?? '23:00'}</span>
      </div>
      <div className="mt-2 flex items-center gap-4 text-xs text-slate-400">
        <span className="flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-sky-500" />
          Semua Query
        </span>
        <span className="flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-red-500" />
          Pelanggaran
        </span>
      </div>
    </div>
  );
};

interface CategoryBarChartProps {
  data: CategoryStat[];
}

export const CategoryChart: React.FC<CategoryBarChartProps> = ({ data }) => {
  const total = Math.max(
    1,
    data.reduce((acc, item) => acc + item.count, 0),
  );

  if (data.length === 0) {
    return (
      <p className="py-8 text-center text-sm text-slate-500">
        Belum ada data kategori hari ini.
      </p>
    );
  }

  return (
    <div className="space-y-3">
      {data.map((item) => {
        const meta = getCategoryMeta(item.category);
        const pct = Math.round((item.count / total) * 100);
        return (
          <div key={item.category} className="space-y-1">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-slate-200">{meta.label}</span>
              <span className="text-slate-400">
                {item.count.toLocaleString('id-ID')} ({pct}%)
              </span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-slate-800">
              <div
                className="h-full rounded-full transition-all"
                style={{ width: `${Math.max(2, pct)}%`, backgroundColor: meta.barColor }}
              />
            </div>
          </div>
        );
      })}
    </div>
  );
};
