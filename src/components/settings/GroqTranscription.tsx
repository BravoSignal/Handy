import React from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "../../hooks/useSettings";
import { ApiKeyField } from "./PostProcessingSettingsApi/ApiKeyField";

/** Transcription through Groq instead of the local model. Shares the Groq key
 * with post-processing. */
export const GroqTranscription: React.FC = React.memo(() => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, updatePostProcessApiKey, isUpdating } =
    useSettings();

  const enabled = getSetting("groq_transcription") ?? false;
  const apiKey = getSetting("post_process_api_keys")?.groq ?? "";

  return (
    <>
      <ToggleSwitch
        checked={enabled}
        onChange={(value) => updateSetting("groq_transcription", value)}
        isUpdating={isUpdating("groq_transcription")}
        label={t("settings.groqTranscription.label")}
        description={t("settings.groqTranscription.description")}
        descriptionMode="inline"
        grouped={true}
      />
      {enabled && (
        <SettingContainer
          title={t("settings.groqTranscription.apiKey")}
          description={t("settings.groqTranscription.apiKeyDescription")}
          descriptionMode="tooltip"
          layout="stacked"
          grouped={true}
        >
          <div className="flex items-center gap-3">
            <ApiKeyField
              value={apiKey}
              onBlur={(value) => updatePostProcessApiKey("groq", value.trim())}
              disabled={isUpdating("post_process_api_key:groq")}
              placeholder="gsk_..."
            />
            <button
              type="button"
              className="text-sm underline whitespace-nowrap cursor-pointer"
              onClick={() =>
                openUrl("https://console.groq.com/keys").catch(console.error)
              }
            >
              {t("settings.groqTranscription.getKey")}
            </button>
          </div>
        </SettingContainer>
      )}
    </>
  );
});

GroqTranscription.displayName = "GroqTranscription";
