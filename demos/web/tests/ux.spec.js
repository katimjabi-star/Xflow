import { expect, test } from "@playwright/test";

const ERROR_CODES = [
  "ModelMissing",
  "ModelCorrupt",
  "AudioPermissionDenied",
  "AudioDeviceLost",
  "InferenceFailure",
  "ManifestInvalid",
  "OutOfMemory",
];

async function dismissSheet(page) {
  const allow = page.getByRole("button", { name: "Allow microphone" });
  if (await allow.isVisible().catch(() => false)) {
    await allow.click();
  }
}

test("permission explainer shows once with privacy claim", async ({ page }) => {
  await page.goto("/");
  const sheet = page.getByRole("dialog", { name: "Microphone access" });
  await expect(sheet).toBeVisible();
  await expect(sheet).toContainText("zero audio egress");
  await page.getByRole("button", { name: "Allow microphone" }).click();
  await expect(sheet).not.toBeVisible();
  await page.reload();
  await expect(sheet).not.toBeVisible();
});

test("listening affordance appears instantly on tap", async ({ page }) => {
  await page.goto("/");
  await dismissSheet(page);
  const fab = page.getByTestId("mic-fab");
  await fab.click();
  await expect(fab).toHaveAttribute("data-state", "listening", {
    timeout: 100,
  });
});

test("partial text visible within 500 ms of speech onset, zero layout shift", async ({
  page,
}) => {
  await page.goto("/");
  await page.evaluate(() => {
    window.__cls = 0;
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        if (!entry.hadRecentInput) {
          window.__cls += entry.value;
        }
      }
    }).observe({ type: "layout-shift", buffered: true });
  });
  await dismissSheet(page);
  await page.getByTestId("mic-fab").click();

  await page.waitForFunction(
    () => window.__xvoiceMetrics?.ttfpMs !== undefined,
    null,
    { timeout: 90000 },
  );
  const ttfp = await page.evaluate(() => window.__xvoiceMetrics.ttfpMs);
  expect(ttfp).toBeLessThan(500);
  await expect(page.getByTestId("live-partial")).toBeVisible();

  const stableBefore = await page
    .getByTestId("live-partial")
    .locator(".stable")
    .textContent();
  await page.waitForTimeout(1500);
  const cls = await page.evaluate(() => window.__cls);
  expect(cls).toBeLessThan(0.02);
  const stableAfter = await page
    .getByTestId("live-partial")
    .locator(".stable")
    .textContent()
    .catch(() => stableBefore);
  expect(stableAfter.startsWith(stableBefore.slice(0, 8))).toBeTruthy();
});

test("final transcript lands and stats footer reports latency", async ({
  page,
}) => {
  await page.goto("/");
  await dismissSheet(page);
  await page.getByTestId("mic-fab").click();
  await expect(
    page.getByTestId("transcript").locator(".utterance.settled"),
  ).toHaveCount(1, { timeout: 90000 });
  await expect(page.getByTestId("transcript")).toContainText("iron hammer", {
    ignoreCase: true,
  });
  const footer = page.getByTestId("stats-footer");
  await expect(footer).not.toContainText("ttfp—");
});

test("every error code renders a recovery UI", async ({ page }) => {
  await page.goto("/");
  await dismissSheet(page);
  for (const code of ERROR_CODES) {
    await page.evaluate((c) => window.__xvoiceInjectError(c), code);
    const card = page.getByTestId(`error-${code}`);
    await expect(card).toBeVisible();
    await expect(card.getByRole("button").first()).toBeVisible();
    await expect(card.locator("h3")).not.toHaveText("");
    await card.getByLabel("Dismiss").click();
    await expect(card).not.toBeVisible();
  }
});

test("space bar toggles the mic and controls are labeled", async ({ page }) => {
  await page.goto("/");
  await dismissSheet(page);
  await page.locator("body").press("Space");
  await expect(page.getByTestId("mic-fab")).toHaveAttribute(
    "data-state",
    "listening",
  );
  await expect(
    page.getByRole("button", { name: "Stop listening" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "settings" }).click();
  await expect(
    page.getByRole("button", { name: "Close settings" }),
  ).toBeVisible();
});
