import { expect, signIn, test } from "./fixtures";

test("a customer request is picked up, answered and resolved on time", async ({ page, consoleErrors }) => {
  void consoleErrors;
  const subject = `Beans never arrived ${Date.now()}`;

  // 1. A customer uses the public form.
  await page.goto("/request");
  await expect(page.getByText("Kopi Kotak Support")).toBeVisible();
  await page.getByLabel("Your name").fill("Playwright Customer");
  await page.getByLabel("Email").fill("playwright@example.com");
  await page.getByLabel("Subject").fill(subject);
  await page.getByLabel("Message").fill("My December box hasn't arrived yet.");
  await page.getByRole("button", { name: "Send request" }).click();
  const receipt = page.getByText(/^#\d+$/);
  await expect(receipt).toBeVisible();
  const number = (await receipt.textContent())!.slice(1);

  // 2. An agent finds it in the unassigned queue.
  await signIn(page, "aisyah@deskclock.test");
  await page.getByRole("link", { name: "Unassigned" }).first().click();
  await expect(page.getByRole("tab", { name: "Unassigned" })).toHaveAttribute("aria-selected", "true");
  await page.getByLabel("Search tickets").fill(`#${number}`);
  await page.getByLabel("Search tickets").press("Enter");
  await page.getByRole("link", { name: new RegExp(subject) }).first().click();
  await expect(page.getByRole("heading", { name: new RegExp(subject) })).toBeVisible();
  await expect(page.getByTestId("clock-First response")).toContainText(/On track|At risk|Breached/i);

  // 3. Reply and wait on the customer: the resolution clock pauses.
  await page.getByLabel("Reply", { exact: true }).fill("Sorry about that! Could you confirm your address?");
  await page.getByLabel("Status after sending").selectOption("pending");
  await page.getByRole("button", { name: "Send reply" }).click();
  await expect(page.getByTestId("clock-Resolution")).toContainText("Paused");
  await expect(page.getByTestId("clock-First response")).toContainText(/Met|Missed/);
  await expect(page.getByLabel("Assignee")).toHaveValue(/.+/);

  // 4. The customer phones back; logging it reopens the ticket.
  await page.getByRole("tab", { name: "Log customer message" }).click();
  await page.getByLabel("Log customer message").fill("Customer called: address is correct, unit 12-3.");
  await page.getByRole("button", { name: "Log message" }).click();
  await expect(page.getByText("changed status from Pending to Open")).toBeVisible();

  // 5. Resolve with a reply.
  await page.getByRole("tab", { name: "Reply" }).click();
  await page.getByLabel("Reply", { exact: true }).fill("A replacement box ships today.");
  await page.getByLabel("Status after sending").selectOption("resolved");
  await page.getByRole("button", { name: "Send reply" }).click();
  await expect(page.getByTestId("clock-Resolution")).toContainText(/Met|Missed/);
  await expect(page.getByRole("button", { name: "Reopen" })).toBeVisible();
});

test("an admin works the breached queue and checks reports", async ({ page, consoleErrors }) => {
  void consoleErrors;
  await signIn(page, "maya@deskclock.test");
  await expect(page.getByText("First reply on time")).toBeVisible();
  await page.getByRole("link", { name: /Breached/ }).first().click();
  await expect(page.getByRole("tab", { name: "Breached" })).toHaveAttribute("aria-selected", "true");
  await page.getByRole("link", { name: /Checkout shows error 500/ }).first().click();
  await expect(page.getByTestId("clock-First response")).toContainText("Breached");

  // Admins can reassign.
  await page.getByLabel("Assignee").selectOption({ label: "Aisyah Karim" });
  await expect(page.getByText("assigned it to Aisyah Karim")).toBeVisible();

  await page.getByRole("link", { name: "Reports" }).first().click();
  await expect(page.getByRole("heading", { name: "Tickets per day" })).toBeVisible();
  await page.getByRole("button", { name: "Show table" }).click();
  await expect(page.getByRole("columnheader", { name: "Created" })).toBeVisible();

  await page.getByRole("link", { name: "Settings" }).first().click();
  await expect(page.getByRole("checkbox", { name: "Saturday" })).toBeChecked();
  await expect(page.getByText("Christmas Day")).toBeVisible();
});

test("phones get a bottom tab bar and stacked ticket cards @mobile", async ({ page, consoleErrors }) => {
  void consoleErrors;
  await signIn(page, "ben@deskclock.test");
  const tabBar = page.getByRole("navigation", { name: "Main" }).last();
  await expect(tabBar).toBeVisible();
  await tabBar.getByRole("link", { name: "Tickets" }).click();
  await expect(page.getByRole("table")).toBeHidden();
  await expect(page.getByRole("listitem").filter({ hasText: "#" }).first()).toBeVisible();
});
