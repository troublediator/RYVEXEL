import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { LocaleProvider } from "../../i18n/LocaleContext";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cancelScan, getScanResults, resumeScan, startProfileScan } from "../../services/ipc";
import type { ScanResultsResponse, ScanStatus } from "../../types/ipc";
import { SecurityScannerPage } from "./SecurityScannerPage";

const getLatestScan = vi.fn();

vi.mock("../../services/ipc", () => ({
  getSettings: () => Promise.resolve({ uiLanguage: "en", loadMode: "balanced", historySessionLimit: 50, historyMaxAgeDays: 90, hideStoreBlock: true }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
  getScanProfiles: () =>
    Promise.resolve([{ kind: "full", roots: [{ path: "/tmp/isolated", label: "Test" }], unavailable: [], notes: [] }]),
  getLatestScan: () => getLatestScan(),
  getScanResults: vi.fn(),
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
    vi.resetAllMocks();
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

  function results(status: ScanStatus, extra: Partial<ScanResultsResponse> = {}, errorMessage: string | null = null) {
    return {
      session: {
        id: "sess-2", kind: "custom", status, loadMode: "balanced", startedAt: "2026-12-22T00:00:00Z",
        finishedAt: null, filesChecked: 1, filesSkipped: 0, threatsFound: 0,
        errorCode: errorMessage ? "SCAN_INTERRUPTED" : null, errorMessage,
      },
      totalFiles: 1,
      files: [],
      threatScan: null,
      ...extra,
    } as ScanResultsResponse;
  }
  const open = () => render(<LocaleProvider><SecurityScannerPage /></LocaleProvider>);

  it("requires confirmation before a full scan and resets it afterwards", async () => {
    getLatestScan.mockResolvedValue(null);
    vi.mocked(startProfileScan).mockResolvedValue({ sessionId: "sess-2" } as Awaited<ReturnType<typeof startProfileScan>>);
    vi.mocked(getScanResults).mockResolvedValue(results("completed"));
    open();
    const full = await screen.findByRole("button", { name: "Full Scan" });
    expect(full).toBeDisabled();
    fireEvent.click(screen.getByLabelText(/I confirm a full scan/));
    fireEvent.click(full);
    expect(startProfileScan).toHaveBeenCalledWith("full", true);
    await waitFor(() => expect(screen.getByLabelText(/I confirm a full scan/)).not.toBeChecked());
    await waitFor(() => expect(screen.getByLabelText(/I confirm a full scan/)).toBeEnabled());
    expect(full).toBeDisabled();
  });

  it("reattaches to a running scan and shows the cancelled result", async () => {
    getLatestScan.mockResolvedValue(results("running"));
    vi.mocked(getScanResults).mockResolvedValue(results("running"));
    vi.mocked(cancelScan).mockImplementation(async () => {
      vi.mocked(getScanResults).mockResolvedValue(results("cancelled"));
    });
    open();
    const cancel = await screen.findByRole("button", { name: "Cancel" });
    await waitFor(() => expect(cancel).toBeEnabled());
    fireEvent.click(cancel);
    expect(await screen.findByText(/cancelled/)).toBeInTheDocument();
    expect(cancel).toBeDisabled();
  });

  it("polls again after resuming a paused scan", async () => {
    getLatestScan.mockResolvedValue(results("paused"));
    vi.mocked(getScanResults).mockResolvedValue(results("completed"));
    vi.mocked(resumeScan).mockResolvedValue(undefined);
    open();
    const resume = await screen.findByRole("button", { name: "Resume" });
    await waitFor(() => expect(resume).toBeEnabled());
    fireEvent.click(resume);
    expect(await screen.findByText(/completed/)).toBeInTheDocument();
  });

  it("shows why a stored scan failed", async () => {
    getLatestScan.mockResolvedValue(results("failed", {}, "Interrupted by exit."));
    open();
    expect(await screen.findByText("Scan error: Interrupted by exit.")).toBeInTheDocument();
  });

  it("pages and searches stored files", async () => {
    getLatestScan.mockResolvedValue(results("completed", { totalFiles: 150 }));
    vi.mocked(getScanResults).mockResolvedValue(results("completed", { totalFiles: 150 }));
    open();
    fireEvent.click(await screen.findByRole("button", { name: "Next page" }));
    await waitFor(() => expect(getScanResults).toHaveBeenCalledWith("sess-2", 100, ""));
    vi.mocked(getScanResults).mockResolvedValue(results("completed", { totalFiles: 0 }));
    fireEvent.change(screen.getByLabelText("Search stored files"), { target: { value: "abc" } });
    await waitFor(() => expect(getScanResults).toHaveBeenCalledWith("sess-2", 0, "abc"));
    expect(await screen.findByText("No stored files matched this search.")).toBeInTheDocument();
  });
});
