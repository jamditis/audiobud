import { useTranslation } from "react-i18next";
import type { PermissionSnapshot } from "@/lib/permission-controller";
import HandyTextLogo from "../icons/HandyTextLogo";
import { Keyboard, Mic, Check, Loader2 } from "lucide-react";

interface AccessibilityOnboardingProps {
  permissions: PermissionSnapshot;
  onRequestAccessibility: () => Promise<void>;
  onRequestMicrophone: () => Promise<void>;
}

const AccessibilityOnboarding: React.FC<AccessibilityOnboardingProps> = ({
  permissions,
  onRequestAccessibility,
  onRequestMicrophone,
}) => {
  const { t } = useTranslation();
  const isMacOS = permissions.platform === "macos";
  const isWindows = permissions.platform === "windows";
  const showMicrophonePermission = isMacOS || isWindows;
  const showAccessibilityPermission = isMacOS;
  const hasPermissionAction =
    (showMicrophonePermission && permissions.microphone !== "granted") ||
    (showAccessibilityPermission && permissions.accessibility !== "granted");

  const handleGrantAccessibility = async () => {
    try {
      await onRequestAccessibility();
    } catch (error) {
      console.error("Failed to request accessibility permission:", error);
    }
  };

  const handleGrantMicrophone = async () => {
    try {
      await onRequestMicrophone();
    } catch (error) {
      console.error("Failed to request microphone permission:", error);
    }
  };

  const isChecking =
    (isMacOS &&
      permissions.accessibility === "checking" &&
      permissions.microphone === "checking") ||
    (isWindows && permissions.microphone === "checking");

  // Still checking platform/initial permissions
  if (isChecking) {
    return (
      <div className="h-screen w-screen flex items-center justify-center">
        <Loader2 className="w-8 h-8 animate-spin text-text/50" />
      </div>
    );
  }

  // All permissions granted - show success briefly
  if (permissions.allGranted) {
    return (
      <div className="h-screen w-screen flex flex-col items-center justify-center gap-4">
        <div className="p-4 rounded-full bg-emerald-500/20">
          <Check className="w-12 h-12 text-emerald-400" />
        </div>
        <p className="text-lg font-medium text-text">
          {t("onboarding.permissions.allGranted")}
        </p>
      </div>
    );
  }

  // Show permissions request screen
  return (
    <div className="h-screen w-screen flex flex-col p-6 gap-6 items-center justify-center">
      <div className="flex flex-col items-center gap-2">
        <HandyTextLogo width={200} />
      </div>

      <div className="max-w-md w-full flex flex-col items-center gap-4">
        <div className="text-center mb-2">
          <h2 className="text-xl font-semibold text-text mb-2">
            {t("onboarding.permissions.title")}
          </h2>
          <p className="text-text/70">
            {t("onboarding.permissions.description")}
          </p>
          {permissions.error !== null && (
            <div className="flex flex-col items-center gap-2 mt-2" role="alert">
              <p className="text-sm text-red-400">
                {t(
                  permissions.error === "check"
                    ? "onboarding.permissions.errors.checkFailed"
                    : "onboarding.permissions.errors.requestFailed",
                )}
              </p>
              {permissions.error === "check" && !hasPermissionAction && (
                <button
                  onClick={
                    isWindows ? handleGrantMicrophone : handleGrantAccessibility
                  }
                  className="px-3 py-1.5 rounded-lg bg-mid-gray/10 border border-mid-gray/60 hover:border-logo-primary text-sm"
                >
                  {t("accessibility.openSettings")}
                </button>
              )}
            </div>
          )}
        </div>

        {/* Microphone Permission Card */}
        {showMicrophonePermission && (
          <div className="w-full p-4 rounded-lg bg-white/5 border border-mid-gray/20">
            <div className="flex items-center gap-4">
              <div className="p-3 rounded-full bg-logo-primary/20 shrink-0">
                <Mic className="w-6 h-6 text-logo-primary" />
              </div>
              <div className="flex-1 min-w-0">
                <h3 className="font-medium text-text">
                  {t("onboarding.permissions.microphone.title")}
                </h3>
                <p className="text-sm text-text/60 mb-3">
                  {t("onboarding.permissions.microphone.description")}
                  {isMacOS && permissions.microphone !== "granted" && (
                    <> {t("onboarding.permissions.microphone.settingsHelp")}</>
                  )}
                </p>
                {permissions.microphone === "granted" ? (
                  <div className="flex items-center gap-2 text-emerald-400 text-sm">
                    <Check className="w-4 h-4" />
                    {t("onboarding.permissions.granted")}
                  </div>
                ) : permissions.microphone === "waiting" ? (
                  <div className="flex items-center gap-2 text-text/50 text-sm">
                    <Loader2 className="w-4 h-4 animate-spin" />
                    {t("onboarding.permissions.waiting")}
                  </div>
                ) : (
                  <button
                    onClick={handleGrantMicrophone}
                    className="px-4 py-2 rounded-lg bg-logo-primary hover:bg-logo-primary/90 text-white text-sm font-medium transition-colors"
                  >
                    {isWindows
                      ? t("accessibility.openSettings")
                      : t("onboarding.permissions.grant")}
                  </button>
                )}
              </div>
            </div>
          </div>
        )}

        {/* Accessibility Permission Card */}
        {showAccessibilityPermission && (
          <div className="w-full p-4 rounded-lg bg-white/5 border border-mid-gray/20">
            <div className="flex items-center gap-4">
              <div className="p-3 rounded-full bg-logo-primary/20 shrink-0">
                <Keyboard className="w-6 h-6 text-logo-primary" />
              </div>
              <div className="flex-1 min-w-0">
                <h3 className="font-medium text-text">
                  {t("onboarding.permissions.accessibility.title")}
                </h3>
                <p className="text-sm text-text/60 mb-3">
                  {t("onboarding.permissions.accessibility.description")}
                  {permissions.accessibility !== "granted" && (
                    <>
                      {" "}
                      {t("onboarding.permissions.accessibility.settingsHelp")}
                    </>
                  )}
                </p>
                {permissions.accessibility === "granted" ? (
                  <div className="flex items-center gap-2 text-emerald-400 text-sm">
                    <Check className="w-4 h-4" />
                    {t("onboarding.permissions.granted")}
                  </div>
                ) : permissions.accessibility === "waiting" ? (
                  <div className="flex items-center gap-2 text-text/50 text-sm">
                    <Loader2 className="w-4 h-4 animate-spin" />
                    {t("onboarding.permissions.waiting")}
                  </div>
                ) : (
                  <button
                    onClick={handleGrantAccessibility}
                    className="px-4 py-2 rounded-lg bg-logo-primary hover:bg-logo-primary/90 text-white text-sm font-medium transition-colors"
                  >
                    {t("accessibility.openSettings")}
                  </button>
                )}
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};

export default AccessibilityOnboarding;
