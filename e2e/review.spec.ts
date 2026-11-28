import { expect, test, type Page } from '@playwright/test';

async function scan(page: Page, query = '') {
  await page.goto('/' + query);
  await page.getByRole('button', { name: /Scan C:/ }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible({ timeout: 10_000 });
}

async function go(page: Page, section: string) {
  await page.getByRole('navigation', { name: 'Sections' }).getByRole('button', { name: section, exact: true }).click();
}

const review = (page: Page) => page.getByRole('dialog', { name: 'Review before cleaning' });

test.describe('review screen (task 5.3)', () => {
  test('Review & Clean opens the review and removes nothing', async ({ page }) => {
    await scan(page);
    await go(page, 'Smart Cleanup');
    await page.getByRole('checkbox', { name: 'Select Your temporary files' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    await expect(review(page)).toBeVisible();
    await expect(review(page).getByText('Nothing has been removed yet')).toBeVisible();
    await expect(page.getByTestId('review-total')).toHaveText('14.9 GB');
    await expect(page.getByTestId('review-destination')).toContainText('Recycle Bin');
    // Nothing was run: History is still empty.
    await review(page).getByRole('button', { name: 'Cancel', exact: true }).click();
    await go(page, 'History');
    await expect(page.getByText('No cleanups yet')).toBeVisible();
  });

  test('every CAUTION item must be acknowledged before confirming', async ({ page }) => {
    await scan(page);
    await go(page, 'Smart Cleanup');
    await page.getByRole('checkbox', { name: 'Select Downloads' }).check();
    await page.getByRole('checkbox', { name: 'Select Zoom recordings' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    const confirm = page.getByTestId('confirm');
    await expect(confirm).toBeDisabled();
    await expect(confirm).toHaveText('2 items need acknowledgement');
    const acks = review(page).getByRole('checkbox', { name: 'I understand' });
    await acks.nth(0).check();
    await expect(confirm).toHaveText('1 item needs acknowledgement');
    await expect(confirm).toBeDisabled();
    await acks.nth(1).check();
    await expect(confirm).toBeEnabled();
    await expect(confirm).toContainText('Move');
  });

  test('cancel keeps the selection', async ({ page }) => {
    await scan(page);
    await go(page, 'Smart Cleanup');
    await page.getByRole('checkbox', { name: 'Select Your temporary files' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    await review(page).getByRole('button', { name: 'Cancel', exact: true }).click();
    await expect(review(page)).toBeHidden();
    await expect(page.getByRole('checkbox', { name: 'Select Your temporary files' })).toBeChecked();
    await expect(page.getByTestId('selected-total')).toHaveText('14.9 GB');
  });

  test('items can be removed from the review', async ({ page }) => {
    await scan(page);
    await go(page, 'Smart Cleanup');
    await page.getByRole('checkbox', { name: 'Select Your temporary files' }).check();
    await page.getByRole('checkbox', { name: 'Select Discord cache' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    await expect(page.getByTestId('review-item')).toHaveCount(2);
    await review(page).getByRole('button', { name: 'Remove Discord cache from this cleanup' }).click();
    await expect(page.getByTestId('review-item')).toHaveCount(1);
    await expect(page.getByTestId('review-total')).toHaveText('14.9 GB');
  });

  test('unknown items are reviewed as CAUTION', async ({ page }) => {
    await scan(page);
    await go(page, 'Large Files');
    await page.getByRole('checkbox', { name: 'Select wedding-final.mkv' }).check();
    await go(page, 'Explorer');
    // Select an unknown folder from Explorer too.
    await page.getByRole('list', { name: 'Folder contents' }).getByRole('button', { name: /Users/ }).dblclick();
    await page.getByRole('list', { name: 'Folder contents' }).getByRole('button', { name: /alex/ }).dblclick();
    await page.getByRole('list', { name: 'Folder contents' }).getByRole('button', { name: /AppData/ }).dblclick();
    await page.getByRole('list', { name: 'Folder contents' }).getByRole('button', { name: /Local/ }).dblclick();
    await page.getByRole('checkbox', { name: 'Select FooBar Tools' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    const unknown = page.getByTestId('review-item').filter({ hasText: 'FooBar Tools' });
    await expect(unknown.getByText('Sweep does not recognize this item.')).toBeVisible();
    await expect(unknown.getByRole('checkbox', { name: 'I understand' })).toBeVisible();
  });

  test('a full cleanup reports what happened and lands in History', async ({ page }) => {
    await scan(page);
    await go(page, 'Smart Cleanup');
    await page.getByRole('checkbox', { name: 'Select Your temporary files' }).check();
    await page.getByRole('checkbox', { name: 'Select Discord cache' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    await page.getByTestId('confirm').click();
    const done = page.getByRole('dialog', { name: /Cleanup finished/ });
    await expect(done).toBeVisible({ timeout: 10_000 });
    await expect(done.getByText('Partly removed', { exact: true })).toBeVisible();
    await expect(done.getByText(/In use/).first()).toBeVisible();
    await expect(page.getByTestId('selection-bar')).toContainText('Nothing is selected');
    await done.getByRole('button', { name: /View in History/ }).click();
    await expect(page.getByTestId('history-entry')).toHaveCount(1);
    await expect(page.getByText('Restore it from the Recycle Bin.').first()).toBeVisible();
    await expect(page.getByText('Original location').first()).toBeVisible();
  });
});

test.describe('permanent delete (task 5.4)', () => {
  test('is off by default and needs a 2 second hold when on', async ({ page }) => {
    await scan(page);
    await go(page, 'Settings');
    const toggle = page.getByRole('switch', { name: 'Delete permanently' });
    await expect(toggle).not.toBeChecked();
    await toggle.check();
    await go(page, 'Smart Cleanup');
    await page.getByRole('checkbox', { name: 'Select Discord cache' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    await expect(page.getByTestId('review-destination')).toContainText('Deleted permanently');
    await expect(review(page).getByText('These items cannot be restored.')).toBeVisible();

    const hold = page.getByTestId('hold-confirm');
    // A click is not enough.
    await hold.click();
    await page.waitForTimeout(300);
    await expect(review(page)).toBeVisible();
    // Holding for 2 seconds confirms.
    await hold.hover();
    await page.mouse.down();
    await page.waitForTimeout(2300);
    await page.mouse.up();
    await expect(page.getByRole('dialog', { name: /Cleanup finished/ })).toBeVisible({ timeout: 10_000 });
    await expect(page.getByText('Deleted permanently.')).toBeVisible();
  });

  test('items too big for the Recycle Bin also need the hold', async ({ page }) => {
    await scan(page);
    await go(page, 'Dev Junk');
    await page.getByRole('checkbox', { name: 'Select target' }).check();
    await page.getByRole('button', { name: /Review & Clean/ }).click();
    await expect(review(page).getByText(/too big for the Recycle Bin/)).toBeVisible();
    await expect(page.getByTestId('hold-confirm')).toBeVisible();
  });
});

test('stop leaves the rest untouched (task 6.5)', async ({ page }) => {
  await scan(page, '?slowclean');
  await go(page, 'Smart Cleanup');
  await page.getByRole('checkbox', { name: 'Select all safe items in Temporary files' }).check();
  await page.getByRole('button', { name: /Review & Clean/ }).click();
  await page.getByTestId('confirm').click();
  await expect(page.getByRole('heading', { name: 'Cleaning…' })).toBeVisible();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByRole('dialog', { name: /Cleanup stopped/ })).toBeVisible({ timeout: 10_000 });
  await expect(page.getByTestId('not-started')).not.toHaveText('0');
});

test('clear history needs confirming (task 7.3)', async ({ page }) => {
  await scan(page);
  await go(page, 'Smart Cleanup');
  await page.getByRole('checkbox', { name: 'Select Discord cache' }).check();
  await page.getByRole('button', { name: /Review & Clean/ }).click();
  await page.getByTestId('confirm').click();
  await page.getByRole('button', { name: 'Back to results' }).click();
  await go(page, 'Settings');
  await page.getByRole('button', { name: 'Clear history…' }).click();
  await page.getByRole('button', { name: 'Keep' }).click();
  await go(page, 'History');
  await expect(page.getByTestId('history-entry')).toHaveCount(1);
  await go(page, 'Settings');
  await page.getByRole('button', { name: 'Clear history…' }).click();
  await page.getByRole('button', { name: 'Clear all history' }).click();
  await expect(page.getByText('History cleared.')).toBeVisible();
  await go(page, 'History');
  await expect(page.getByText('No cleanups yet')).toBeVisible();
});

test.describe('native tools (task 6.8)', () => {
  test('Windows.old routes to Storage Sense after confirmation', async ({ page }) => {
    await scan(page);
    await go(page, 'Smart Cleanup');
    await page.getByRole('button', { name: 'Open Storage Sense' }).click();
    const dialog = page.getByRole('dialog', { name: 'Open Storage Sense' });
    await expect(dialog.getByText("Sweep doesn't delete this as files")).toBeVisible();
    await dialog.getByRole('button', { name: 'Open it' }).click();
    await expect(dialog.getByRole('status')).toContainText('Storage settings are open');
    await dialog.getByRole('button', { name: 'Done' }).click();
    await expect(dialog).toBeHidden();
  });

  test('docker prune shows what it does, then its output', async ({ page }) => {
    await scan(page);
    await go(page, 'Dev Junk');
    await page.getByRole('button', { name: /Run docker system prune/ }).click();
    const dialog = page.getByRole('dialog', { name: 'Run docker system prune' });
    await expect(dialog.getByText(/volumes \(your databases\) are kept/)).toBeVisible();
    await dialog.getByRole('button', { name: 'Run it' }).click();
    await expect(dialog.getByLabel('Tool output')).toContainText('Total reclaimed space');
    await expect(dialog.getByRole('status')).toContainText('Docker removed unused images');
  });

  test('cancel runs nothing', async ({ page }) => {
    await scan(page);
    await go(page, 'Smart Cleanup');
    await page.getByRole('button', { name: 'Open Storage Sense' }).click();
    await page.getByRole('dialog', { name: 'Open Storage Sense' }).getByRole('button', { name: 'Cancel' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });
});
