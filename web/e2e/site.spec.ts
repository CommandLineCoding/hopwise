import { expect, test } from '@playwright/test';

test('the front page, the library and the guide open and have a heading', async ({ page }) => {
  for (const path of ['/about', '/library', '/guide', '/about/privacy', '/about/changes']) {
    await page.goto(path);
    await expect(page.getByRole('heading', { level: 1 }).first()).toBeVisible();
  }
});

test('the site sends the security headers and the page names its own address', async ({ page, request }) => {
  const response = await request.get('/');
  const headers = response.headers();
  expect(headers['content-security-policy']).toContain("default-src 'self'");
  expect(headers['x-content-type-options']).toBe('nosniff');
  expect(headers['x-frame-options']).toBe('DENY');
  await page.goto('/library/first-ping-and-arp');
  await expect(page.locator('link[rel="canonical"]')).toHaveAttribute('href', 'https://hopwise.commandlinecoding.in/library/first-ping-and-arp');
});

test('the sitemap lists the labs, and robots.txt points to it', async ({ request }) => {
  const sitemap = await (await request.get('/sitemap.xml')).text();
  expect(sitemap).toContain('/library/first-ping-and-arp');
  expect(sitemap).toContain('<urlset');
  expect(await (await request.get('/robots.txt')).text()).toContain('Sitemap: https://hopwise.commandlinecoding.in/sitemap.xml');
});

test('the footer says which version and build this is', async ({ page }) => {
  await page.goto('/about');
  await expect(page.locator('footer')).toContainText(/Version \d+\.\d+\.\d+/);
});
