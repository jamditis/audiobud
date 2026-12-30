import React from "react";
import { useTranslation } from "react-i18next";
import { type } from "@tauri-apps/plugin-os";
import { ShowOverlay } from "../ShowOverlay";
import { ModelUnloadTimeoutSetting } from "../ModelUnloadTimeout";
import { DictionaryGuide } from "../DictionaryGuide";
import { CustomWords } from "../CustomWords";
import { WordReplacements } from "../WordReplacements";
import { PersonalizationSettings } from "../PersonalizationSettings";
import { RawOutput } from "../RawOutput";
import { FormatNumbers } from "../FormatNumbers";
import { FormatRawOutput } from "../FormatRawOutput";
import { ShortcutInput } from "../ShortcutInput";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { StartHidden } from "../StartHidden";
import { AutostartToggle } from "../AutostartToggle";
import { ShowTrayIcon } from "../ShowTrayIcon";
import { PasteMethodSetting } from "../PasteMethod";
import { OutputTargetLock } from "../OutputTargetLock";
import { OutputProfiles } from "../OutputProfiles";
import { ClipboardHandlingSetting } from "../ClipboardHandling";
import { AutoSubmit } from "../AutoSubmit";
import { PostProcessingToggle } from "../PostProcessingToggle";
import { AppendTrailingSpace } from "../AppendTrailingSpace";
import { HistoryLimit } from "../HistoryLimit";
import { RecordingRetentionPeriodSelector } from "../RecordingRetentionPeriod";
import { ExperimentalToggle } from "../ExperimentalToggle";
import { useSettings } from "../../../hooks/useSettings";
import { KeyboardImplementationSelector } from "../debug/KeyboardImplementationSelector";
import { AccelerationSelector } from "../AccelerationSelector";
import { LazyStreamClose } from "../LazyStreamClose";
import { UpdateChecksToggle } from "../UpdateChecksToggle";

export const AdvancedSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const experimentalEnabled = getSetting("experimental_enabled") || false;
  // The target lock has a Windows backend only for now (issue #119). Everywhere
  // else it is always Unsupported, so the controls would never do anything
  // (#266 review).
  const isWindows = type() === "windows";
  const experimentalTargetingEnabled = isWindows && experimentalEnabled;

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup title={t("settings.advanced.groups.app")}>
        <StartHidden descriptionMode="tooltip" grouped={true} />
        {/* The Mac build is sandboxed, and a sandboxed app cannot register the
            LaunchAgent this switch writes. */}
        {isWindows && (
          <AutostartToggle descriptionMode="tooltip" grouped={true} />
        )}
        <ShowTrayIcon descriptionMode="tooltip" grouped={true} />
        <ShowOverlay descriptionMode="tooltip" grouped={true} />
        <ModelUnloadTimeoutSetting descriptionMode="tooltip" grouped={true} />
        <UpdateChecksToggle descriptionMode="tooltip" grouped={true} />
        <ExperimentalToggle descriptionMode="tooltip" grouped={true} />
      </SettingsGroup>

      <SettingsGroup title={t("settings.advanced.groups.output")}>
        <PasteMethodSetting descriptionMode="tooltip" grouped={true} />

        <ClipboardHandlingSetting descriptionMode="tooltip" grouped={true} />
        <AutoSubmit descriptionMode="tooltip" grouped={true} />
        {/* Per-app output settings (#123) need the window backend to know which
            app a transcript is going to, and that is Windows-only for now
            (#119), so the list is hidden where it could never take effect. */}
        {isWindows && (
          <OutputProfiles descriptionMode="tooltip" grouped={true} />
        )}
      </SettingsGroup>

      <SettingsGroup title={t("settings.advanced.groups.transcription")}>
        <DictionaryGuide grouped />
        <CustomWords descriptionMode="tooltip" grouped />
        <WordReplacements descriptionMode="tooltip" grouped />
        <PersonalizationSettings descriptionMode="tooltip" grouped />
        <FormatNumbers descriptionMode="tooltip" grouped={true} />
        <RawOutput descriptionMode="tooltip" grouped={true} />
        <FormatRawOutput descriptionMode="tooltip" grouped={true} />
        <ShortcutInput shortcutId="transcribe_raw" grouped={true} />
        <AppendTrailingSpace descriptionMode="tooltip" grouped={true} />
      </SettingsGroup>

      <SettingsGroup title={t("settings.advanced.groups.history")}>
        <HistoryLimit descriptionMode="tooltip" grouped={true} />
        <RecordingRetentionPeriodSelector
          descriptionMode="tooltip"
          grouped={true}
        />
      </SettingsGroup>

      {experimentalEnabled && (
        <SettingsGroup title={t("settings.advanced.groups.experimental")}>
          {experimentalTargetingEnabled && (
            <>
              <OutputTargetLock descriptionMode="tooltip" grouped={true} />
              <ShortcutInput shortcutId="toggle_target_lock" grouped={true} />
              <ShortcutInput shortcutId="pick_output_window" grouped={true} />
            </>
          )}
          <PostProcessingToggle descriptionMode="tooltip" grouped={true} />
          <KeyboardImplementationSelector
            descriptionMode="tooltip"
            grouped={true}
          />
          <AccelerationSelector descriptionMode="tooltip" grouped={true} />
          <LazyStreamClose descriptionMode="tooltip" grouped={true} />
        </SettingsGroup>
      )}
    </div>
  );
};
