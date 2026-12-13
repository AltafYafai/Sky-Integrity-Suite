import { expect, test } from "./fixtures"

test("shows the ZygiskNext provider and bundled modules", async ({ page, open }) => {
  await open("/zygisk")
  await expect(page.getByText("ZygiskNext", { exact: true }).first()).toBeVisible()
  await expect(page.getByText("1.5.3").first()).toBeVisible()
  await expect(page.getByText("hma_oss_zygisk, zygisk-detach, zygisksu")).toBeVisible()
  await expect(page.getByText("zygisk-detach", { exact: true }).first()).toBeVisible()
})

test("disables ZygiskNext only after confirmation", async ({ page, open }) => {
  await open("/zygisk")
  await page.getByRole("button", { name: "Disable", exact: true }).first().click()
  const dialog = page.getByRole("alertdialog")
  await expect(dialog).toBeVisible()
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click()
  await page.getByRole("button", { name: "Disable", exact: true }).first().click()
  await dialog.getByRole("button", { name: "Disable", exact: true }).click()
  await expect(page.getByText("Saved")).toBeVisible()
  await expect(page.getByRole("button", { name: "Enable", exact: true }).first()).toBeVisible()
})
