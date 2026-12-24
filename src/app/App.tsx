import { Navigate, Route, Routes } from "react-router-dom";
import { LocaleProvider } from "../i18n/LocaleContext";
import { AppShell } from "../layouts/AppShell";
import { ApplicationManagerPage } from "../pages/ApplicationManager/ApplicationManagerPage";
import { CleanupPage } from "../pages/Cleanup/CleanupPage";
import { DashboardPage } from "../pages/Dashboard/DashboardPage";
import { DiskAnalyzerPage } from "../pages/DiskAnalyzer/DiskAnalyzerPage";
import { HistoryPage } from "../pages/History/HistoryPage";
import { QuarantinePage } from "../pages/Quarantine/QuarantinePage";
import { SecurityScannerPage } from "../pages/SecurityScanner/SecurityScannerPage";
import { SettingsPage } from "../pages/Settings/SettingsPage";
import { SystemMonitorPage } from "../pages/SystemMonitor/SystemMonitorPage";

export function App() {
  return (
    <LocaleProvider>
      <Routes>
        <Route element={<AppShell />}>
          <Route index element={<DashboardPage />} />
          <Route path="security-scanner" element={<SecurityScannerPage />} />
          <Route path="disk-analyzer" element={<DiskAnalyzerPage />} />
          <Route path="application-manager" element={<ApplicationManagerPage />} />
          <Route path="system-monitor" element={<SystemMonitorPage />} />
          <Route path="cleanup" element={<CleanupPage />} />
          <Route path="quarantine" element={<QuarantinePage />} />
          <Route path="history" element={<HistoryPage />} />
          <Route path="settings" element={<SettingsPage />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Route>
      </Routes>
    </LocaleProvider>
  );
}
