export type NavItem = {
  to: string;
  labelKey:
    | "dashboard"
    | "securityScanner"
    | "diskAnalyzer"
    | "applicationManager"
    | "systemMonitor"
    | "cleanup"
    | "quarantine"
    | "history"
    | "settings";
  testId: string;
};

export const NAV_ITEMS: NavItem[] = [
  { to: "/", labelKey: "dashboard", testId: "nav-dashboard" },
  { to: "/security-scanner", labelKey: "securityScanner", testId: "nav-security-scanner" },
  { to: "/disk-analyzer", labelKey: "diskAnalyzer", testId: "nav-disk-analyzer" },
  {
    to: "/application-manager",
    labelKey: "applicationManager",
    testId: "nav-application-manager",
  },
  { to: "/system-monitor", labelKey: "systemMonitor", testId: "nav-system-monitor" },
  { to: "/cleanup", labelKey: "cleanup", testId: "nav-cleanup" },
  { to: "/quarantine", labelKey: "quarantine", testId: "nav-quarantine" },
  { to: "/history", labelKey: "history", testId: "nav-history" },
  { to: "/settings", labelKey: "settings", testId: "nav-settings" },
];
