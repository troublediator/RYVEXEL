import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LocaleProvider } from "../../i18n/LocaleContext";
import { QuarantinePage } from "./QuarantinePage";

const quarantineSelectedFile = vi.fn();
const listQuarantineItems = vi.fn(() =>
  Promise.resolve({
    items: [],
    storePath: "/tmp/quarantine-store",
    notes: ["Quarantine, restore, and permanent delete require confirmation."],
  }),
);

vi.mock("../../services/ipc", () => ({
  listQuarantineItems: () => listQuarantineItems(),
  quarantineSelectedFile: (...args: unknown[]) => quarantineSelectedFile(...args),
  restoreQuarantineItem: vi.fn(),
  deleteQuarantineItem: vi.fn(),
  verifyQuarantineItem: vi.fn(),
  getSettings: () =>
    Promise.resolve({
      loadMode: "balanced",
      historySessionLimit: 50,
      historyMaxAgeDays: 90,
      hideStoreBlock: true,
      uiLanguage: "en",
    }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
}));

describe("QuarantinePage", () => {
  afterEach(() => {
    cleanup();
    quarantineSelectedFile.mockReset();
  });

  it("keeps quarantine disabled until the original-removal confirm is checked", async () => {
    render(
      <LocaleProvider>
        <QuarantinePage />
      </LocaleProvider>,
    );
    const path = await screen.findByLabelText("File path");
    const reason = screen.getByLabelText("Reason");
    const submit = screen.getByRole("button", { name: "Quarantine file" });
    fireEvent.change(path, { target: { value: "/tmp/sample.bin" } });
    fireEvent.change(reason, { target: { value: "test reason" } });
    expect(submit).toBeDisabled();
    fireEvent.click(
      screen.getByLabelText(
        /I confirm the original file may be removed after a verified quarantine copy exists/,
      ),
    );
    expect(submit).not.toBeDisabled();
    fireEvent.change(path, { target: { value: "/tmp/other.bin" } });
    expect(submit).toBeDisabled();
  });
});
