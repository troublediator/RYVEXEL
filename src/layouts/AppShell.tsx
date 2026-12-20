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
  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-name">RYVEXEL</div>
          <div className="brand-note">Working name · Foundation</div>
        </div>
        <nav className="nav-list" aria-label="Main">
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
                {item.label}
              </NavLink>
            );
          })}
        </nav>
        <div className="sidebar-foot">
          Store advertising stays hidden until a shop URL and text are provided.
        </div>
      </aside>
      <div className="main">
        <div className="topbar">
          <div className="topbar-title">Local desktop shell</div>
          <div className="topbar-title">No network required</div>
        </div>
        <main className="content">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
