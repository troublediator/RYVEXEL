import {
  Activity,
  AppWindow,
  Clock3,
  HardDrive,
  LayoutDashboard,
  Settings,
  Shield,
  ShieldAlert,
  Trash2,
} from "lucide-react";
import { NavLink, Outlet } from "react-router-dom";
import { NAV_ITEMS } from "../app/navigation";
import { useLocale } from "../i18n/LocaleContext";

const ICONS = {
  "/": LayoutDashboard,
  "/security-scanner": Shield,
  "/disk-analyzer": HardDrive,
  "/application-manager": AppWindow,
  "/system-monitor": Activity,
  "/cleanup": Trash2,
  "/quarantine": ShieldAlert,
  "/history": Clock3,
  "/settings": Settings,
} as const;

export function AppShell() {
  const { messages } = useLocale();

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-name">RYVEXEL</div>
          <div className="brand-note">{messages.brandNote}</div>
        </div>
        <nav className="nav-list" aria-label={messages.navAria}>
          {NAV_ITEMS.map((item) => {
            const Icon = ICONS[item.to as keyof typeof ICONS];
            return (
              <NavLink
                key={item.to}
                to={item.to}
                end={item.to === "/"}
                className={({ isActive }) =>
                  isActive ? "nav-link active" : "nav-link"
                }
                data-testid={item.testId}
              >
                <Icon size={16} aria-hidden="true" />
                {messages.nav[item.labelKey]}
              </NavLink>
            );
          })}
        </nav>
        <div className="sidebar-foot">{messages.sidebarStore}</div>
      </aside>
      <div className="main">
        <div className="topbar">
          <div className="topbar-title">{messages.topbarShell}</div>
          <div className="topbar-title">{messages.topbarOffline}</div>
        </div>
        <main className="content">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
