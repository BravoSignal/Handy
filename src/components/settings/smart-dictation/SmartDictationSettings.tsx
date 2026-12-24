import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { type } from "@tauri-apps/plugin-os";
import { X } from "lucide-react";
import type { DictationStyle, Snippet } from "@/bindings";
import { useSettings } from "../../../hooks/useSettings";
import { Button } from "../../ui/Button";
import { Dropdown } from "../../ui/Dropdown";
import { Input } from "../../ui/Input";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { Textarea } from "../../ui/Textarea";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { CustomWords } from "../CustomWords";
import { GroqTranscription } from "../GroqTranscription";
import { GroqUsage } from "./GroqUsage";

const StyleSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const style = getSetting("dictation_style") ?? "off";
  const instructions = getSetting("custom_style_instructions") ?? "";

  const options = [
    { value: "off", label: t("settings.smartDictation.style.options.off") },
    { value: "clean", label: t("settings.smartDictation.style.options.clean") },
    { value: "email", label: t("settings.smartDictation.style.options.email") },
    { value: "chat", label: t("settings.smartDictation.style.options.chat") },
    {
      value: "prompt",
      label: t("settings.smartDictation.style.options.prompt"),
    },
    { value: "notes", label: t("settings.smartDictation.style.options.notes") },
    {
      value: "custom",
      label: t("settings.smartDictation.style.options.custom"),
    },
  ];

  return (
    <SettingsGroup title={t("settings.smartDictation.style.title")}>
      <SettingContainer
        title={t("settings.smartDictation.style.label")}
        description={t("settings.smartDictation.style.description")}
        descriptionMode="inline"
        grouped={true}
      >
        <Dropdown
          options={options}
          selectedValue={style}
          onSelect={(value) =>
            updateSetting("dictation_style", value as DictationStyle)
          }
          disabled={isUpdating("dictation_style")}
        />
      </SettingContainer>
      {style === "custom" && (
        <SettingContainer
          title={t("settings.smartDictation.style.instructions")}
          description={t("settings.smartDictation.style.description")}
          descriptionMode="tooltip"
          layout="stacked"
          grouped={true}
        >
          <Textarea
            className="w-full"
            defaultValue={instructions}
            onBlur={(e) =>
              updateSetting("custom_style_instructions", e.target.value)
            }
          />
        </SettingContainer>
      )}
    </SettingsGroup>
  );
};

const SpeakingSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  return (
    <SettingsGroup title={t("settings.smartDictation.commands.title")}>
      <ToggleSwitch
        checked={getSetting("voice_commands") ?? false}
        onChange={(value) => updateSetting("voice_commands", value)}
        isUpdating={isUpdating("voice_commands")}
        label={t("settings.smartDictation.commands.voice")}
        description={t("settings.smartDictation.commands.voiceDescription")}
        descriptionMode="inline"
        grouped={true}
      />
      <ToggleSwitch
        checked={getSetting("command_mode") ?? false}
        onChange={(value) => updateSetting("command_mode", value)}
        isUpdating={isUpdating("command_mode")}
        label={t("settings.smartDictation.commands.command")}
        description={t("settings.smartDictation.commands.commandDescription")}
        descriptionMode="inline"
        grouped={true}
      />
    </SettingsGroup>
  );
};

const SnippetSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const snippets: Snippet[] = getSetting("snippets") ?? [];
  const [trigger, setTrigger] = useState("");
  const [text, setText] = useState("");
  const complete = trigger.trim() !== "" && text !== "";

  const add = () => {
    if (!complete) return;
    updateSetting("snippets", [
      ...snippets.filter((s) => s.trigger !== trigger.trim()),
      { trigger: trigger.trim(), text },
    ]);
    setTrigger("");
    setText("");
  };

  return (
    <SettingsGroup title={t("settings.smartDictation.snippets.title")}>
      <div className="px-4 py-3 space-y-2">
        <Input
          type="text"
          className="w-full"
          variant="compact"
          value={trigger}
          onChange={(e) => setTrigger(e.target.value)}
          placeholder={t("settings.smartDictation.snippets.trigger")}
        />
        <Textarea
          className="w-full"
          variant="compact"
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder={t("settings.smartDictation.snippets.text")}
        />
        <Button
          onClick={add}
          disabled={!complete || isUpdating("snippets")}
          variant="primary"
          size="md"
        >
          {t("settings.advanced.customWords.add")}
        </Button>
      </div>
      {snippets.map((snippet) => (
        <div
          key={snippet.trigger}
          className="flex items-start justify-between gap-3 px-4 py-2 text-sm"
        >
          <div className="min-w-0">
            <p className="font-semibold">{snippet.trigger}</p>
            <p className="text-ink-3 whitespace-pre-wrap break-words">
              {snippet.text}
            </p>
          </div>
          <Button
            variant="secondary"
            size="sm"
            disabled={isUpdating("snippets")}
            onClick={() =>
              updateSetting(
                "snippets",
                snippets.filter((s) => s.trigger !== snippet.trigger),
              )
            }
            aria-label={t("settings.advanced.customWords.remove", {
              word: snippet.trigger,
            })}
          >
            <X className="w-3 h-3" />
          </Button>
        </div>
      ))}
    </SettingsGroup>
  );
};

const DictionarySettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  return (
    <SettingsGroup title={t("settings.smartDictation.dictionary.title")}>
      <CustomWords descriptionMode="tooltip" grouped={true} />
      {/* Reading other apps' text fields is only built for Windows. */}
      {type() === "windows" && (
        <ToggleSwitch
          checked={getSetting("learn_corrections") ?? false}
          onChange={(value) => updateSetting("learn_corrections", value)}
          isUpdating={isUpdating("learn_corrections")}
          label={t("settings.smartDictation.dictionary.learn")}
          description={t("settings.smartDictation.dictionary.learnDescription")}
          descriptionMode="inline"
          grouped={true}
        />
      )}
    </SettingsGroup>
  );
};

export const SmartDictationSettings: React.FC = () => {
  const { t } = useTranslation();

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup title={t("settings.groqTranscription.title")}>
        <GroqTranscription />
        <GroqUsage />
      </SettingsGroup>
      <StyleSettings />
      <SpeakingSettings />
      <SnippetSettings />
      <DictionarySettings />
    </div>
  );
};
