// Opens the site in Chromium for looking at it: by default with a made-up inventory already imported.
// Needs Playwright and a running copy of the site, for example after tools/site.sh:
//   python3 -m http.server 4780 --bind 127.0.0.1 --directory target/site
// In a script of your own, kept outside the repository:
//   const {open} = require('<repository>/tools/ui/open.js');
//   const {page, errors, close} = await open('http://127.0.0.1:4780/', {width: 375, height: 800, lang: 'ru', theme: 'light', inventory: false});
// `errors` collects what the page writes to the console as errors and what it throws.
const {chromium} = require('playwright');
const path = require('path');

async function open(address, {width = 1440, height = 900, lang = 'en', theme = 'dark', inventory = true} = {}) {
  const browser = await chromium.launch();
  const context = await browser.newContext({viewport: {width, height}});
  const page = await context.newPage(), errors = [];
  page.setDefaultTimeout(10000);
  page.on('console', m => m.type() === 'error' && errors.push(m.text()));
  page.on('pageerror', e => errors.push(String(e)));
  await page.goto(address);
  if (inventory) {
    // English first: the buttons are found by their names
    await page.goto(new URL('#artifacts', address).href);
    await page.getByRole('button', {name: 'Import', exact: true}).first().click();
    await page.locator('input[type=file]').first().setInputFiles(path.join(__dirname, 'inventory.json'));
    await page.getByRole('dialog').getByRole('button', {name: 'Save', exact: true}).click();
    await page.waitForFunction(() => localStorage.getItem('mine'));
  }
  await page.evaluate(([l, t]) => { localStorage.setItem('lang', l); localStorage.setItem('theme', t); }, [lang, theme]);
  await page.goto(address);
  await page.reload();
  return {page, errors, close: () => browser.close()};
}

module.exports = {open};
