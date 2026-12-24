import { cleanup, render, screen } from "@testing-library/react";
import { LocaleProvider } from "../../i18n/LocaleContext";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SecurityScannerPage } from "./SecurityScannerPage";

const getLatestScan = vi.fn();

vi.mock("../../services/ipc", () => ({
  getSettings: () => Promise.resolve({ uiLanguage: "en", loadMode: "balanced", historySessionLimit: 50, historyMaxAgeDays: 90, hideStoreBlock: true }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
  getScanProfiles: () => Promise.resolve([]),
  getLatestScan: () => getLatestScan(),
  getScanResults: vi.fn(),
  getScanStatus: vi.fn(),
  startScan: vi.fn(),
  startProfileScan: vi.fn(),
  pauseScan: vi.fn(),
  resumeScan: vi.fn(),
  cancelScan: vi.fn(),
  listenProgress: () => Promise.resolve(() => undefined),
}));

describe("SecurityScannerPage", () => {
  afterEach(() => {
    cleanup();
    getLatestScan.mockReset();
  });

  it("states that an empty indicator database is not a clean-machine result", async () => {
    getLatestScan.mockResolvedValue(null);
    render(<LocaleProvider><SecurityScannerPage /></LocaleProvider>);
    expect(
      await screen.findByText(
        /An empty indicator database is not a clean-machine result/,
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/This page shows only stored results and does not show sample detections/),
    ).toBeInTheDocument();
  });

  it("does not treat zero stored findings as a clean result when the shipped DB is empty", async () => {
    getLatestScan.mockResolvedValue({
      session: {
        id: "sess-1",
        kind: "custom",
        status: "completed",
        loadMode: "balanced",
        startedAt: "2026-12-22T00:00:00Z",
        finishedAt: "2026-12-22T00:01:00Z",
        filesChecked: 2,
        filesSkipped: 0,
        threatsFound: 0,
        errorCode: null,
        errorMessage: null,
      },
      totalFiles: 2,
      files: [],
      threatScan: {
        status: {
          indicatorDatabaseInstalled: false,
          indicatorSource: "crates/ryvexel-detect/indicators/local-indicators.json",
          indicatorLabel: "local",
          indicatorVersion: "",
          indicatorLicense: "",
          indicatorCount: 0,
          yara: {
            engineAvailable: true,
            rulesInstalled: false,
            ruleCount: 0,
            source: "crates/ryvexel-detect/rules/local-rules.yar",
            note: "Shipped rules are empty.",
          },
          authenticode: "unavailable",
          behavioral: "unavailable",
          notes: ["Empty indicator database is not evidence that files are clean."],
        },
        detections: [],
        filesAnalyzed: 2,
        filesSkipped: 0,
        corruptPeFiles: 0,
      },
    });
    render(<LocaleProvider><SecurityScannerPage /></LocaleProvider>);
    expect(
      await screen.findByText(
        /That is not a statement that the files are clean/,
      ),
    ).toBeInTheDocument();
    expect(screen.getByText(/Indicator database installed:\s*no/)).toBeInTheDocument();
    expect(screen.getByText(/YARA rules installed:\s*no/)).toBeInTheDocument();
    expect(
      screen.getByText(/Empty indicator database is not evidence that files are clean/),
    ).toBeInTheDocument();
  });
});
