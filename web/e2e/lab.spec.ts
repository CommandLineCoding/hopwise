import { expect, test, type Page } from '@playwright/test';

/** Anything the page logs as an error, and every content security policy violation. */
function watchForProblems(page: Page): string[] {
  const problems: string[] = [];
  page.on('pageerror', (error) => problems.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') problems.push(message.text());
  });
  void page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) => console.error(`CSP ${e.violatedDirective} ${e.blockedURI}`));
  });
  return problems;
}

test('the library opens a lab in the workspace with its guide', async ({ page }) => {
  const problems = watchForProblems(page);
  await page.goto('/library/first-ping-and-arp');
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await page.getByRole('button', { name: 'Open in Hopwise' }).click();
  await expect(page.locator('canvas')).toHaveCount(1);
  await expect(page.getByText('Guided lab')).toBeVisible();
  expect(problems).toEqual([]);
});

test('a ping from a PC terminal gets an answer, and the guide ticks the step', async ({ page }) => {
  const problems = watchForProblems(page);
  await page.goto('/library/first-ping-and-arp');
  await page.getByRole('button', { name: 'Open in Hopwise' }).click();
  await expect(page.locator('canvas')).toHaveCount(1);

  // The hidden device list is the way to the panel from the keyboard.
  await page.getByRole('button', { name: /^PC0,/ }).focus();
  await page.keyboard.press('Enter');
  await page.getByRole('tab', { name: 'Terminal' }).click();
  await page.locator('.xterm-helper-textarea').focus();
  await page.keyboard.type('ping -c 1 192.168.1.11\n');
  await expect(page.locator('.xterm-rows')).toContainText('1 received', { timeout: 15_000 });

  await page.getByRole('button', { name: 'Check my work' }).click();
  await expect(page.locator('aside.lab')).toContainText(/checks passed|Done/);
  expect(problems).toEqual([]);
});

test('the report asks who made it and opens a page of its own to print', async ({ page }) => {
  const problems = watchForProblems(page);
  // The page that is printed is removed again once the printer is done, which can be at once in a browser
  // with no printer. So the page is kept as soon as it is added.
  await page.addInitScript(() => {
    new MutationObserver((records) => {
      for (const record of records) {
        for (const node of record.addedNodes) {
          if (node instanceof HTMLIFrameElement) (window as unknown as { reportPage: string }).reportPage = node.srcdoc;
        }
      }
    }).observe(document, { childList: true, subtree: true });
  });
  await page.goto('/library/first-ping-and-arp');
  await page.getByRole('button', { name: 'Open in Hopwise' }).click();
  await expect(page.locator('canvas')).toHaveCount(1);
  await page.getByRole('button', { name: 'Main menu' }).click();
  await page.getByRole('menuitem', { name: /Print lab report/ }).click();
  await page.getByLabel('Name').fill('Asha Menon');
  await page.getByRole('button', { name: 'Print' }).click();
  await page.waitForFunction(() => 'reportPage' in window, undefined, { timeout: 30_000 });
  const html = await page.evaluate(() => (window as unknown as { reportPage: string }).reportPage);
  expect(html).toContain('Name: Asha Menon');
  expect(html).toContain('Configuration of the routers and switches');
  expect(problems).toEqual([]);
});
