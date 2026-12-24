import { cleanup, render, screen } from "@testing-library/react";
import { LocaleProvider } from "../../i18n/LocaleContext";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiskAnalyzerPage } from "./DiskAnalyzerPage";

const getLatestDiskAnalysis = vi.fn();

vi.mock("../../services/ipc", () => ({
  getSettings: () => Promise.resolve({ uiLanguage: "en", loadMode: "balanced", historySessionLimit: 50, historyMaxAgeDays: 90, hideStoreBlock: true }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
  listMountedFilesystems: () =>
    Promise.resolve({
      available: true,
      hostLabel: "Linux mounts from this host",
      filesystems: [],
      notes: ["Windows drive letters are not invented."],
    }),
  getLatestDiskAnalysis: () => getLatestDiskAnalysis(),
  getDiskAnalysis: vi.fn(),
  startDiskAnalysis: vi.fn(),
  getScanStatus: vi.fn(),
  pauseScan: vi.fn(),
  resumeScan: vi.fn(),
  cancelScan: vi.fn(),
  listenProgress: () => Promise.resolve(() => undefined),
}));

describe("DiskAnalyzerPage", () => {
  afterEach(() => {
    cleanup();
    getLatestDiskAnalysis.mockReset();
  });

  it("does not invent drive sizes before a walk finishes", async () => {
    getLatestDiskAnalysis.mockResolvedValue(null);
    render(<LocaleProvider><DiskAnalyzerPage /></LocaleProvider>);
    expect(
      await screen.findByText(
        /No drive sizes are shown until that walk finishes/,
      ),
    ).toBeInTheDocument();
    expect(screen.getByText(/Windows drive letters are not invented/)).toBeInTheDocument();
  });

  it("states a walk does not classify threats and empty DB is not clean", async () => {
    getLatestDiskAnalysis.mockResolvedValue({
      session: {
        id: "disk-1",
        kind: "disk",
        status: "completed",
        loadMode: "balanced",
        startedAt: "2026-12-22T00:00:00Z",
        finishedAt: "2026-12-22T00:01:00Z",
        filesChecked: 1,
        filesSkipped: 0,
        threatsFound: 0,
        errorCode: null,
        errorMessage: null,
      },
      totalBytes: 4,
      allocatedBytes: 4096,
      files: [],
      listedFileCount: 0,
      storedFileCount: 1,
      largestFolders: [],
      typeTotals: [],
      duplicates: [],
      grouping: null,
      threatDetection: "notRun",
    });
    render(<LocaleProvider><DiskAnalyzerPage /></LocaleProvider>);
    expect(
      await screen.findByText(
        /This directory walk does not classify files as threats/,
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/An empty indicator database is not a clean-machine result/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Grouping has not been stored for this session. No application groups are invented/),
    ).toBeInTheDocument();
  });
});
