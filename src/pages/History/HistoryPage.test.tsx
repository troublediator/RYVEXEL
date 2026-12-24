import { cleanup, render, screen } from "@testing-library/react";
import { LocaleProvider } from "../../i18n/LocaleContext";
import { afterEach, describe, expect, it, vi } from "vitest";
import { HistoryPage } from "./HistoryPage";

vi.mock("../../services/ipc", () => ({
  getSettings: () => Promise.resolve({ uiLanguage: "en", loadMode: "balanced", historySessionLimit: 50, historyMaxAgeDays: 90, hideStoreBlock: true }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
  getHistory: () =>
    Promise.resolve({
      sessions: [],
      detections: [],
      cleanups: [],
      quarantines: [],
      limits: { sessionLimit: 50, maxAgeDays: 90 },
      notes: ["History is read from the local database within retention limits."],
    }),
}));

describe("HistoryPage", () => {
  afterEach(() => {
    cleanup();
  });

  it("shows empty-database honesty instead of a completed scan", async () => {
    render(<LocaleProvider><HistoryPage /></LocaleProvider>);
    expect(
      await screen.findByText(
        /An empty database is not displayed as a completed scan/,
      ),
    ).toBeInTheDocument();
    expect(screen.getByText(/Session limit 50/)).toBeInTheDocument();
  });
});
