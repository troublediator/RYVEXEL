export type NavItem = {
  to: string;
  label: string;
  testId: string;
};

export const NAV_ITEMS: NavItem[] = [
  { to: "/", label: "Dashboard", testId: "nav-dashboard" },
  { to: "/security-scanner", label: "Security Scanner", testId: "nav-security-scanner" },
  { to: "/disk-analyzer", label: "Disk Analyzer", testId: "nav-disk-analyzer" },
  { to: "/application-manager", label: "Application Manager", testId: "nav-application-manager" },
  { to: "/system-monitor", label: "System Monitor", testId: "nav-system-monitor" },
  { to: "/cleanup", label: "Cleanup", testId: "nav-cleanup" },
  { to: "/quarantine", label: "Quarantine", testId: "nav-quarantine" },
  { to: "/history", label: "History", testId: "nav-history" },
  { to: "/settings", label: "Settings", testId: "nav-settings" },
];
