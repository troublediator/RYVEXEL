import { cleanup, render, screen } from "@testing-library/react";
import { LocaleProvider } from "../../i18n/LocaleContext";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DashboardPage } from "./DashboardPage";

const getSystemOverview = vi.fn();

vi.mock("../../services/ipc", () => ({
  getSettings: () => Promise.resolve({ uiLanguage: "en", loadMode: "balanced", historySessionLimit: 50, historyMaxAgeDays: 90, hideStoreBlock: true }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
  getSystemOverview: () => getSystemOverview(),
}));

describe("DashboardPage", () => {
  afterEach(() => {
    cleanup();
    getSystemOverview.mockReset();
  });

  it("uses EmptyState only when data has not been collected", async () => {
    getSystemOverview.mockResolvedValue({
      dataStatus: "notCollected",
      lastScan: null,
      threatCount: null,
      drives: [],
      loadLabel: null,
      notes: ["Overview values come only from stored scans or this host."],
    });
    render(<LocaleProvider><DashboardPage /></LocaleProvider>);
    expect(await screen.findByTestId("empty-state")).toBeInTheDocument();
    expect(screen.getByText(/No security percentage is shown/)).toBeInTheDocument();
  });

  it("keeps honesty copy muted when partial data exists", async () => {
    getSystemOverview.mockResolvedValue({
      dataStatus: "partial",
      lastScan: {
        id: "s1",
        kind: "quick",
        status: "completed",
        filesChecked: 3,
        filesSkipped: 0,
        startedAt: "2026-12-22T00:00:00Z",
        finishedAt: "2026-12-22T00:01:00Z",
        errorMessage: null,
      },
      threatCount: 0,
      drives: [],
      loadLabel: null,
      notes: ["Partial overview from stored scans."],
    });
    render(<LocaleProvider><DashboardPage /></LocaleProvider>);
    expect(
      await screen.findByText(/Partial data from stored scans or this machine/),
    ).toBeInTheDocument();
    expect(screen.queryByTestId("empty-state")).not.toBeInTheDocument();
    expect(screen.getByText(/No security percentage is shown/)).toBeInTheDocument();
  });
});
