import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { NAV_ITEMS } from "./navigation";

vi.mock("../services/ipc", () => ({
  getSystemOverview: () =>
    Promise.resolve({
      dataStatus: "notCollected",
      lastScan: null,
      scanSessionCount: 0,
      threatCount: null,
      drives: [],
      installedAppCount: null,
      cleanableBytes: null,
      loadLabel: null,
      notes: ["Dashboard values come from stored scans or from this host. No security percentage is calculated."],
      databaseRecoveredEmpty: false,
    }),
  getSettings: () =>
    Promise.resolve({
      loadMode: "balanced",
      historySessionLimit: 50,
      historyMaxAgeDays: 90,
      hideStoreBlock: true,
    }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
  getLatestDiskAnalysis: () => Promise.resolve(null),
  getLatestScan: () => Promise.resolve(null),
  listMountedFilesystems: () =>
    Promise.resolve({
      available: false,
      hostLabel: "This host (Linux)",
      filesystems: [],
      notes: ["Mounted filesystems on this page are read from this Linux host. Windows drive letters are not invented."],
    }),
  startDiskAnalysis: () => Promise.resolve({ sessionId: "disk-1" }),
  startScan: () => Promise.resolve({ sessionId: "scan-1" }),
  getScanProfiles: () =>
    Promise.resolve([
      {
        kind: "quick",
        roots: [{ path: "/etc/xdg/autostart", label: "System autostart" }],
        unavailable: [
          {
            label: "Windows user Startup folder",
            path: null,
            reason: "This host is not Windows, so the user Startup folder was not read.",
          },
        ],
        notes: ["An empty indicator database is not a clean-machine result."],
      },
      {
        kind: "full",
        roots: [{ path: "/", label: "This host (Linux) /" }],
        unavailable: [
          {
            label: "Windows drive roots",
            path: null,
            reason: "This host is not Windows, so drive letters were not enumerated or invented.",
          },
        ],
        notes: ["An empty indicator database is not a clean-machine result."],
      },
    ]),
  startProfileScan: () => Promise.resolve({ sessionId: "scan-profile" }),
  cancelScan: () => Promise.resolve(),
  pauseScan: () => Promise.resolve(),
  resumeScan: () => Promise.resolve(),
  getDiskAnalysis: () => Promise.resolve(null),
  getScanResults: () => Promise.resolve(null),
  getScanStatus: () =>
    Promise.resolve({
      id: "scan-1",
      kind: "custom",
      status: "completed",
      loadMode: "balanced",
      startedAt: "2026-12-21T00:00:00Z",
      finishedAt: "2026-12-21T00:00:01Z",
      filesChecked: 0,
      filesSkipped: 0,
      threatsFound: 0,
      errorCode: null,
      errorMessage: null,
    }),
  listenProgress: () => Promise.resolve(() => undefined),
  listQuarantineItems: () =>
    Promise.resolve({
      items: [],
      storePath: "",
      notes: ["A file is copied and hashed before the original is removed."],
    }),
  getCleanupCategories: () => Promise.resolve([]),
  getHistory: () =>
    Promise.resolve({
      limits: { sessionLimit: 50, maxAgeDays: 90, cutoff: "2026-09-22T00:00:00Z" },
      sessions: [],
      detections: [],
      cleanups: [],
      quarantines: [],
      notes: ["This page lists only records stored in the local database."],
    }),
  getApplicationInventory: () =>
    Promise.resolve({
      hostLabel: "This host (Linux)",
      uninstallSourcesAvailable: false,
      appxAvailable: false,
      apps: [],
      notes: [
        "Windows uninstall sources are unavailable on this host: HKLM Uninstall, HKCU Uninstall, and WOW6432Node were not read. No installed applications are invented.",
        "This page does not run an uninstaller.",
      ],
      uninstallEnabled: false,
      residualDeleteEnabled: false,
    }),
  refreshApplicationInventory: () => Promise.reject({ code: "UNAVAILABLE", message: "unavailable", details: null }),
  listApplicationResiduals: () => Promise.resolve({ appId: "", appName: "", installLocation: null, sessionId: null, paths: [], notes: [], deleted: false }),
  getSystemMonitor: () =>
    Promise.resolve({
      hostLabel: "This host (Linux)",
      processSource: "available",
      processes: [],
      startup: {
        available: false,
        status: "Startup items stay unavailable until they are read with documented Windows APIs.",
        rows: [],
      },
      services: {
        available: false,
        status: "Services stay unavailable until they are read with documented Windows APIs.",
        rows: [],
      },
      scheduledTasks: {
        available: false,
        status: "Scheduled tasks stay unavailable until they are read with documented Windows APIs.",
        rows: [],
      },
      network: {
        available: false,
        status: "Network activity stay unavailable until it is read with documented Windows APIs.",
        rows: [],
      },
      notes: ["This page does not stop processes and does not change startup items."],
    }),
}));

function renderApp(path = "/") {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  );
}

afterEach(() => {
  cleanup();
});

describe("navigation", () => {
  it("opens every specification section", async () => {
    const user = userEvent.setup();
    renderApp();

    for (const item of NAV_ITEMS) {
      await user.click(screen.getByTestId(item.testId));
      expect(screen.getByRole("heading", { level: 1, name: item.label })).toBeInTheDocument();
    }
  });

  it("shows an honest empty state and no fabricated threat count", async () => {
    renderApp("/");
    expect(await screen.findByTestId("empty-state")).toHaveTextContent(
      "Data is not available yet",
    );
    expect(screen.queryByText(/virus detected/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/100%/)).not.toBeInTheDocument();
  });

  it("offers a real directory walk and no fake detections", async () => {
    renderApp("/security-scanner");
    expect(await screen.findByRole("button", { name: "Scan directory" })).toBeDisabled();
    expect(screen.queryByText(/virus detected/i)).not.toBeInTheDocument();
    expect(screen.getByText(/does not promise complete detection/i)).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Quick Scan" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Full Scan" })).toBeInTheDocument();
    expect(screen.getByText(/\/etc\/xdg\/autostart/)).toBeInTheDocument();
    expect(screen.getByText(/Windows user Startup folder/)).toBeInTheDocument();
    expect(screen.getAllByText(/not a clean-machine result/i).length).toBeGreaterThan(0);
  });

  it("keeps cleanup categories empty until a real preview", () => {
    renderApp("/cleanup");
    expect(screen.getByRole("button", { name: "Preview directory" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: /delete selected/i })).not.toBeInTheDocument();
    expect(screen.getByTestId("empty-state")).toHaveTextContent(
      "Categories stay empty until a real directory preview finds files",
    );
    expect(screen.getByText(/Temporary Files: 0 files, 0 bytes/)).toBeInTheDocument();
    expect(screen.queryByText(/GB/)).not.toBeInTheDocument();
  });

  it("does not list sample quarantine items", async () => {
    renderApp("/quarantine");
    expect(await screen.findByTestId("empty-state")).toHaveTextContent(
      "No files are in quarantine",
    );
    expect(screen.getByRole("button", { name: "Quarantine file" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Restore" })).not.toBeInTheDocument();
  });

  it("does not invent history rows or a security percentage", async () => {
    renderApp("/history");
    expect(
      await screen.findByText(
        /no scan, detection, cleanup, or quarantine records/,
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText(/virus detected/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/100%/)).not.toBeInTheDocument();
  });

  it("labels host processes and does not offer process stop", async () => {
    renderApp("/system-monitor");
    expect(await screen.findByText(/This host \(Linux\)/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /kill|end process|stop process/i })).not.toBeInTheDocument();
  });

  it("does not invent installed applications on this host", async () => {
    renderApp("/application-manager");
    expect(await screen.findByText(/Windows uninstall sources are unavailable/i)).toBeInTheDocument();
    expect(screen.getByText(/does not list sample programs/i)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^uninstall$/i })).not.toBeInTheDocument();
    expect(screen.queryByText(/World of Tanks/i)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Read uninstall records" })).toBeDisabled();
  });

  it("does not invent application groups before a real walk", async () => {
    renderApp("/disk-analyzer");
    expect(await screen.findByTestId("empty-state")).toHaveTextContent(
      "Enter an absolute directory path to walk real files",
    );
    expect(screen.queryByText(/Threat detection is not installed/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/Drive enumeration is not implemented/i)).not.toBeInTheDocument();
    expect(await screen.findByText(/Windows drive letters are not invented/i)).toBeInTheDocument();
    expect(screen.queryByText(/virus detected/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/World of Tanks/i)).not.toBeInTheDocument();
  });
});
