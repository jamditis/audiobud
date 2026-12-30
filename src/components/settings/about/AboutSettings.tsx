import React, { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useOsType } from "../../../hooks/useOsType";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { Button } from "../../ui/Button";
import { AppDataDirectory } from "../AppDataDirectory";
import { AppLanguageSelector } from "../AppLanguageSelector";
import { LogDirectory } from "../debug";
import { GettingStartedGuide } from "./GettingStartedGuide";
import type { SidebarSection } from "../../Sidebar";

interface AboutSettingsProps {
  /** Lets the guide jump to the settings section that owns a control.
   * Optional so About still renders anywhere a navigator is absent. */
  onNavigate?: (section: SidebarSection) => void;
}

export const AboutSettings: React.FC<AboutSettingsProps> = ({ onNavigate }) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const [version, setVersion] = useState("");

  useEffect(() => {
    const fetchVersion = async () => {
      try {
        const appVersion = await getVersion();
        setVersion(appVersion);
      } catch (error) {
        console.error("Failed to get app version:", error);
        setVersion("0.1.2");
      }
    };

    fetchVersion();
  }, []);

  const handleDonateClick = async () => {
    try {
      await openUrl("https://github.com/sponsors/jamditis");
    } catch (error) {
      console.error("Failed to open donate link:", error);
    }
  };

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup title={t("settings.about.title")}>
        <AppLanguageSelector descriptionMode="tooltip" grouped={true} />
        <GettingStartedGuide onNavigate={onNavigate} />
        <SettingContainer
          title={t("settings.about.version.title")}
          description={t("settings.about.version.description")}
          grouped={true}
        >
          {/* eslint-disable-next-line i18next/no-literal-string */}
          <span className="text-sm font-mono">v{version}</span>
        </SettingContainer>

        {/* App Review guideline 3.1.1 restricts payment links outside in-app
            purchase, so the Mac build has no donation button. */}
        {osType !== "macos" && (
          <SettingContainer
            title={t("settings.about.supportDevelopment.title")}
            description={t("settings.about.supportDevelopment.description")}
            grouped={true}
          >
            <Button variant="primary" size="md" onClick={handleDonateClick}>
              {t("settings.about.supportDevelopment.button")}
            </Button>
          </SettingContainer>
        )}

        <SettingContainer
          title={t("settings.about.sourceCode.title")}
          description={t("settings.about.sourceCode.description")}
          grouped={true}
        >
          <Button
            variant="secondary"
            size="md"
            onClick={() => openUrl("https://github.com/jamditis/audiobud")}
          >
            {t("settings.about.sourceCode.button")}
          </Button>
        </SettingContainer>

        <AppDataDirectory descriptionMode="tooltip" grouped={true} />
        <LogDirectory grouped={true} />
      </SettingsGroup>

      <SettingsGroup title={t("settings.about.acknowledgments.title")}>
        {[
          {
            key: "handy",
            links: [
              { label: "handy.computer", url: "https://handy.computer" },
              { label: "cjpais", url: "https://github.com/cjpais" },
            ],
          },
          {
            key: "parakeet",
            links: [
              { label: "NVIDIA NeMo", url: "https://github.com/NVIDIA/NeMo" },
            ],
          },
          {
            key: "whisper",
            links: [
              {
                label: "whisper.cpp",
                url: "https://github.com/ggerganov/whisper.cpp",
              },
              {
                label: "OpenAI Whisper (MIT License)",
                url: "https://github.com/openai/whisper/blob/main/LICENSE",
              },
            ],
          },
        ].map(({ key, links }) => (
          <SettingContainer
            key={key}
            title={t(`settings.about.acknowledgments.${key}.title`)}
            description={t(`settings.about.acknowledgments.${key}.description`)}
            grouped={true}
            layout="stacked"
          >
            <div className="flex flex-col gap-1.5">
              <div className="text-sm text-mid-gray">
                {t(`settings.about.acknowledgments.${key}.details`)}
              </div>
              <div className="flex flex-wrap gap-x-4 gap-y-1">
                {links.map((link) => (
                  <button
                    key={link.url}
                    type="button"
                    onClick={() => openUrl(link.url)}
                    className="text-sm font-semibold text-logo-primary hover:underline cursor-pointer text-start"
                  >
                    {link.label}
                  </button>
                ))}
              </div>
            </div>
          </SettingContainer>
        ))}
      </SettingsGroup>
    </div>
  );
};
