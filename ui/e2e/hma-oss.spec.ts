import { expect, test } from "./fixtures"

test("shows service status and module details", async ({ page, open }) => {
  await open("/hma-oss")
  await expect(page.getByText("Working", { exact: true }).first()).toBeVisible()
  await expect(page.getByText("oss-179").first()).toBeVisible()
  await expect(page.getByText("hide_my_applist_mock")).toBeVisible()
})

test("lists scoped apps first and edits a rule", async ({ page, open }) => {
  await open("/hma-oss/apps")
  await expect(page.getByText("com.google.android.gms").first()).toBeVisible()
  await page.getByRole("button", { name: /com\.google\.android\.gms/ }).click()
  await page
    .getByRole("button", { name: /Templates/ })
    .first()
    .click()
  await expect(page.getByText("root-apps").first()).toBeVisible()
  await page.getByRole("button", { name: "Cancel", exact: true }).last().click()
  await page.getByRole("button", { name: "Save", exact: true }).click()
  await expect(page.getByText("Saved")).toBeVisible()
})

test("creates a template from the template page", async ({ page, open }) => {
  await open("/hma-oss/templates")
  await expect(page.getByText("root-apps")).toBeVisible()
  await page.getByRole("button", { name: "New blacklist template" }).click()
  await page.getByLabel("Name", { exact: true }).fill("detectors")
  await page.getByRole("button", { name: "Save", exact: true }).click()
  await expect(page.getByText("detectors")).toBeVisible()
})

test("toggles a global setting", async ({ page, open }) => {
  await open("/hma-oss/settings")
  const toggle = page.getByRole("switch").first()
  await expect(toggle).toBeVisible()
  await toggle.click()
  await expect(page.getByText("Saved")).toBeVisible()
})

test("shows runtime log lines and filter stats", async ({ page, open }) => {
  await open("/hma-oss/logs")
  await expect(page.getByText("HMA service initialized in mode 1")).toBeVisible()
  await page.getByRole("tab", { name: "Filter stats" }).click()
  await expect(page.getByText("com.google.android.gms").first()).toBeVisible()
  await expect(page.getByText("42", { exact: true }).first()).toBeVisible()
})

test("lists presets and their members", async ({ page, open }) => {
  await open("/hma-oss/presets")
  await expect(page.getByText("Root managers/Rooted apps")).toBeVisible()
  await page.getByRole("button", { name: /Root managers/ }).click()
  await expect(page.getByText("com.fox2code.mmm").first()).toBeVisible()
})

test("shows backup sections and no conflicts to fix", async ({ page, open }) => {
  await open("/hma-oss/backup")
  await expect(page.getByRole("button", { name: "Export backup" })).toBeVisible()
  await open("/hma-oss/fix")
  await expect(page.getByText("No conflicting HMA modules found.")).toBeVisible()
})

test("opens the bulk wizard", async ({ page, open }) => {
  await open("/hma-oss/bulk")
  await expect(page.getByText("Apps to apply to").first()).toBeVisible()
  await expect(page.getByRole("button", { name: /Apply to 0 apps/ })).toBeDisabled()
})
