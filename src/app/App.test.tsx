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
      notes: ["Drive sizes are not collected in this Foundation build."],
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
    expect(screen.getAllByText("Data is not available yet").length).toBeGreaterThan(1);
  });

  it("does not render a scan action", () => {
    renderApp("/security-scanner");
    expect(screen.queryByRole("button", { name: /scan/i })).not.toBeInTheDocument();
  });

  it("does not render a cleanup action", () => {
    renderApp("/cleanup");
    expect(screen.queryByRole("button", { name: /clean/i })).not.toBeInTheDocument();
  });
});
