import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { HistoryPage } from "./HistoryPage";

vi.mock("../../services/ipc", () => ({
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
    render(<HistoryPage />);
    expect(
      await screen.findByText(
        /An empty database is not displayed as a completed scan/,
      ),
    ).toBeInTheDocument();
    expect(screen.getByText(/Session limit 50/)).toBeInTheDocument();
  });
});
