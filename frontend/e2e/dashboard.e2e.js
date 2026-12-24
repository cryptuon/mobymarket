import { expect, test } from '@playwright/test'

test('explore sample data without a wallet or remote API', async ({ page }) => {
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('response', response => {
    if (!response.ok() && response.status() !== 304) errors.push(response.url())
  })
  await page.route('**/*', route => {
    const url = new URL(route.request().url())
    if (url.origin === 'http://127.0.0.1:4178') return route.continue()
    errors.push(url.origin)
    return route.abort()
  })

  await page.goto('/')
  await expect(page.getByText(/demo data only/i)).toBeVisible()
  await expect(page.getByText('Top Performers')).toBeVisible()
  await page.getByRole('button', { name: 'Risk', exact: true }).click()
  await expect(page.getByText('Risk Metrics')).toBeVisible()
  await expect(page.getByText('Top Performers')).toHaveCount(0)
  await page.getByRole('button', { name: 'Portfolio', exact: true }).click()
  const first = page.getByText(/^Demo asset /).first()
  await expect(first).toHaveText('Demo asset 1')
  await page.getByRole('combobox').selectOption('allocation')
  await expect(first).toHaveText('Demo asset 2')
  await first.click()
  await expect(page.getByText('Total Return', { exact: true })).toBeVisible()
  await expect(page.getByText('35.0%', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Close' }).click()
  await expect(page.getByText('Total Return', { exact: true })).toHaveCount(0)
  expect(errors).toEqual([])
})
