import { expect, test, type Page } from '@playwright/test';

async function scanC(page: Page, query = '') {
  await page.goto('/' + query);
  await page.getByRole('button', { name: /Scan C:/ }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible({ timeout: 10_000 });
}

test('home → scan → shell with every section (task 4.1)', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/');
  await expect(page.getByRole('heading', { name: "Find out what's filling your drive" })).toBeVisible();
  await page.getByRole('button', { name: /Scan C:/ }).click();
  await expect(page.getByRole('heading', { name: /Scanning/ })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible({ timeout: 10_000 });

  const nav = page.getByRole('navigation', { name: 'Sections' });
  for (const [label, heading] of [
    ['Smart Cleanup', 'Smart Cleanup'],
    ['Large Files', 'Large Files'],
    ['Dev Junk', 'Dev Junk'],
    ['Overview', 'Overview'],
  ]) {
    await nav.getByRole('button', { name: label, exact: true }).click();
    await expect(page.getByRole('heading', { name: heading, level: 1 })).toBeVisible();
  }
  await expect(page.getByTestId('selection-bar')).toContainText('Nothing is selected for you');
  expect(errors).toEqual([]);
});

test('cancelling a scan keeps partial results', async ({ page }) => {
  await page.goto('/?slowscan');
  await page.getByRole('button', { name: /Scan C:/ }).click();
  await expect(page.getByRole('heading', { name: /Scanning/ })).toBeVisible();
  await page.getByRole('button', { name: /Cancel/ }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
  await expect(page.getByText('Partial scan').first()).toBeVisible();
});

test('explorer drills down and back up (task 4.4)', async ({ page }) => {
  await scanC(page);
  await page.getByRole('navigation', { name: 'Sections' }).getByRole('button', { name: 'Explorer' }).click();
  const crumbs = page.getByRole('navigation', { name: 'Breadcrumb' });
  await expect(crumbs).toContainText('C:\\');

  // Double-click the largest cell of the treemap (Users, laid out top-left).
  const map = page.locator('.map canvas');
  await map.dblclick({ position: { x: 30, y: 40 } });
  await expect(crumbs.getByRole('button', { name: 'Users' })).toBeVisible();

  // Then through the list.
  await page.getByRole('list', { name: 'Folder contents' }).getByRole('button', { name: /alex/ }).dblclick();
  await expect(crumbs.getByRole('button', { name: 'alex' })).toBeVisible();

  // Back up via the breadcrumb.
  await crumbs.getByRole('button', { name: 'C:\\' }).click();
  await expect(crumbs.getByRole('button', { name: 'Users' })).toHaveCount(0);
});

test('explorer list keeps all columns visible with the details panel open', async ({ page }) => {
  await scanC(page);
  await page.getByRole('navigation', { name: 'Sections' }).getByRole('button', { name: 'Explorer' }).click();
  await page.getByRole('list', { name: 'Folder contents' }).getByRole('button', { name: /Users/ }).click();
  const panel = page.getByRole('complementary', { name: 'Item details' });
  await expect(panel).toBeVisible();
  const size = page.getByRole('list', { name: 'Folder contents' }).getByText('130 GB');
  await expect(size).toBeVisible();
  const sizeBox = (await size.boundingBox())!;
  const panelBox = (await panel.boundingBox())!;
  expect(sizeBox.x + sizeBox.width).toBeLessThanOrEqual(panelBox.x);
});

test('selection flows from Smart Cleanup to the bar', async ({ page }) => {
  await scanC(page);
  await page.getByRole('button', { name: 'Open Smart Cleanup' }).click();
  await page.getByRole('checkbox', { name: 'Select Your temporary files' }).check();
  await expect(page.getByTestId('selected-total')).toHaveText('14.9 GB');
  await page.getByRole('checkbox', { name: 'Select Your temporary files' }).uncheck();
  await expect(page.getByTestId('selection-bar')).toContainText('Nothing is selected for you');
});

test('200k-row list stays virtualized and scrolls smoothly (task 4.8)', async ({ page }) => {
  await scanC(page, '?big');
  await page.getByRole('navigation', { name: 'Sections' }).getByRole('button', { name: 'Large Files' }).click();
  await page.getByLabel('Minimum size').selectOption({ label: '1 MB' });
  const list = page.getByRole('list', { name: 'Large files' });
  await expect(list).toHaveAttribute('data-total', /^20\d{4}$/, { timeout: 15_000 });

  const result = await list.evaluate(async (el) => {
    const frames: number[] = [];
    let last = performance.now();
    for (let i = 1; i <= 60; i++) {
      el.scrollTop = (el.scrollHeight * i) / 60;
      await new Promise((r) => requestAnimationFrame(() => r(null)));
      const now = performance.now();
      frames.push(now - last);
      last = now;
    }
    frames.sort((a, b) => a - b);
    return {
      rows: el.querySelectorAll('[role="listitem"]').length,
      median: frames[Math.floor(frames.length / 2)],
      atBottom: el.scrollTop + el.clientHeight >= el.scrollHeight - 2,
    };
  });
  expect(result.rows).toBeLessThan(80);
  expect(result.atBottom).toBe(true);
  // Typical frame while jumping through 200k rows: well under 50 ms.
  expect(result.median).toBeLessThan(50);
});
