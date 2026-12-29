import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LocaleProvider } from "../../i18n/LocaleContext";
import { CleanupPage } from "./CleanupPage";

const executeCleanupPreview = vi.fn();

vi.mock("../../services/ipc", () => ({
  getSettings: () => Promise.resolve({ uiLanguage: "en", loadMode: "balanced", historySessionLimit: 50, historyMaxAgeDays: 90, hideStoreBlock: true }),
  updateSettings: (patch: unknown) => Promise.resolve(patch),
  getCleanupCategories: () => Promise.resolve([]),
  previewCleanupDirectory: () =>
    Promise.resolve({
      id: "preview-1",
      root: "/tmp/cleanup-root",
      categories: [
        {
          id: "temporary_files",
          label: "Temporary Files",
          fileCount: 1,
          totalBytes: 12,
          location: "/tmp/cleanup-root",
          consequence: "Removes files whose names end in .tmp or .temp.",
          limitation: null,
          deletable: true,
          files: [{ path: "/tmp/cleanup-root/a.tmp", sizeBytes: 12 }],
        },
      ],
      notes: ["Preview lists only files found under the selected directory."],
    }),
  executeCleanupPreview: (...args: [string, string[], boolean]) =>
    executeCleanupPreview(...args),
}));

describe("CleanupPage", () => {
  afterEach(() => {
    cleanup();
    executeCleanupPreview.mockReset();
  });

  it("keeps delete disabled until the confirm checkbox is checked", async () => {
    const user = userEvent.setup();
    executeCleanupPreview.mockResolvedValue({
      previewId: "preview-1",
      filesDeleted: 1,
      filesFailed: 0,
      bytesFreed: 12,
      failedPaths: [],
    });
    render(<LocaleProvider><CleanupPage /></LocaleProvider>);

    const root = await screen.findByLabelText("Directory path");
    await user.type(root, "/tmp/cleanup-root");
    await user.click(screen.getByRole("button", { name: "Preview directory" }));

    const deleteButton = await screen.findByRole("button", { name: "Delete selected paths" });
    expect(deleteButton).toBeDisabled();

    await user.click(
      screen.getByLabelText(/I confirm deletion of the selected preview paths/),
    );
    expect(deleteButton).not.toBeDisabled();

    await user.click(deleteButton);
    expect(executeCleanupPreview).toHaveBeenCalledWith(
      "preview-1",
      ["/tmp/cleanup-root/a.tmp"],
      true,
    );
    expect(await screen.findByText(/Deleted 1 files, 12 bytes/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete selected paths" })).not.toBeInTheDocument();
  });

  it("drops the preview when the directory changes", async () => {
    const user = userEvent.setup();
    render(<LocaleProvider><CleanupPage /></LocaleProvider>);
    const root = await screen.findByLabelText("Directory path");
    await user.type(root, "/tmp/cleanup-root");
    await user.click(screen.getByRole("button", { name: "Preview directory" }));
    await screen.findByRole("button", { name: "Delete selected paths" });
    await user.type(root, "2");
    expect(screen.queryByRole("button", { name: "Delete selected paths" })).not.toBeInTheDocument();
  });
});
