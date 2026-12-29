import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it, vi } from "vitest";
import { App } from "../../app/App";

const updateSettings = vi.fn(async (patch: Record<string, unknown>) => ({
  loadMode: "balanced",
  historySessionLimit: 50,
  historyMaxAgeDays: 90,
  hideStoreBlock: true,
  uiLanguage: "en",
  ...patch,
}));

vi.mock("../../services/ipc", () => ({
  getSystemOverview: () =>
    Promise.resolve({
      dataStatus: "notCollected",
      lastScan: null,
      scanSessionCount: 0,
      threatCount: null,
      drives: [],
      installedAppCount: null,
      cleanableBytes: null,
      notes: [],
      databaseRecoveredEmpty: false,
    }),
  getSettings: () =>
    Promise.resolve({
      loadMode: "balanced",
      historySessionLimit: 50,
      historyMaxAgeDays: 90,
      hideStoreBlock: true,
      uiLanguage: "en",
    }),
  updateSettings: (patch: unknown) => updateSettings(patch as Record<string, unknown>),
  getLatestDiskAnalysis: () => Promise.resolve(null),
  getLatestScan: () => Promise.resolve(null),
}));

describe("settings", () => {
  it("loads stored values and saves a change through the command client", async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter initialEntries={["/settings"]}>
        <App />
      </MemoryRouter>,
    );

    const loadMode = await screen.findByLabelText("Load mode");
    expect(loadMode).toHaveValue("balanced");
    expect(screen.queryByLabelText("Hide store block")).not.toBeInTheDocument();
    await user.clear(screen.getByLabelText("History session limit"));
    await user.type(screen.getByLabelText("History session limit"), "7");
    await user.selectOptions(screen.getByTestId("settings-language"), "ru");
    await screen.findByRole("heading", { level: 1, name: "Настройки" });
    expect(document.getElementById("history-session-limit")).toHaveValue(7);
    await user.selectOptions(screen.getByTestId("settings-language"), "en");
    await screen.findByRole("heading", { level: 1, name: "Settings" });
    await user.selectOptions(loadMode, "low");
    await user.click(screen.getByRole("button", { name: "Save settings" }));
    expect(updateSettings).toHaveBeenCalled();
    expect(await screen.findByText("Settings saved to the local database.")).toBeInTheDocument();
  });

  it("switches the interface language and persists uiLanguage", async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter initialEntries={["/settings"]}>
        <App />
      </MemoryRouter>,
    );

    const language = await screen.findByTestId("settings-language");
    expect(language).toHaveValue("en");
    await user.selectOptions(language, "ru");
    expect(updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ uiLanguage: "ru" }),
    );
    expect(await screen.findByRole("heading", { level: 1, name: "Настройки" })).toBeInTheDocument();
    expect(screen.getByTestId("nav-dashboard")).toHaveTextContent("Обзор");
  });
});
