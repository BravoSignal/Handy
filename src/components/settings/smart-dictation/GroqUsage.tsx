import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type GroqUsage as Usage } from "@/bindings";

const REFRESH_MS = 5_000;

const minutes = (seconds: number) => (seconds / 60).toFixed(1);

/** How much of Groq's free Whisper plan this computer has used. */
export const GroqUsage: React.FC = () => {
  const { t } = useTranslation();
  const [usage, setUsage] = useState<Usage | null>(null);

  useEffect(() => {
    const refresh = () => {
      commands.getGroqUsage().then(setUsage).catch(console.error);
    };
    refresh();
    const timer = window.setInterval(refresh, REFRESH_MS);
    return () => window.clearInterval(timer);
  }, []);

  if (!usage) return null;

  const bars = [
    {
      label: t("settings.smartDictation.usage.hour"),
      used: usage.hour_seconds,
      limit: usage.hour_limit_seconds,
      text: `${minutes(usage.hour_seconds)} / ${minutes(usage.hour_limit_seconds)} min`,
    },
    {
      label: t("settings.smartDictation.usage.day"),
      used: usage.day_seconds,
      limit: usage.day_limit_seconds,
      text: `${minutes(usage.day_seconds)} / ${minutes(usage.day_limit_seconds)} min`,
    },
    {
      label: t("settings.smartDictation.usage.requests"),
      used: usage.day_requests,
      limit: usage.day_limit_requests,
      text: `${usage.day_requests} / ${usage.day_limit_requests}`,
    },
  ];

  return (
    <div className="px-4 py-3 space-y-2">
      {bars.map((bar) => (
        <div key={bar.label}>
          <div className="flex justify-between gap-3 text-xs">
            <span>{bar.label}</span>
            <span className="text-ink-3 tabular-nums">{bar.text}</span>
          </div>
          <div
            className="h-2 mt-1 rounded-full bg-line overflow-hidden"
            role="progressbar"
            aria-label={bar.label}
            aria-valuemin={0}
            aria-valuemax={bar.limit}
            aria-valuenow={Math.min(bar.used, bar.limit)}
          >
            <div
              className={`h-full rounded-full ${bar.used >= bar.limit * 0.8 ? "bg-red-500" : "bg-logo-primary"}`}
              style={{
                width: `${Math.min(100, (bar.used / bar.limit) * 100)}%`,
              }}
            />
          </div>
        </div>
      ))}
      <p className="text-xs text-ink-3">
        {t("settings.smartDictation.usage.note")}
      </p>
    </div>
  );
};
