const { chromium } = require('playwright-core')
const assert = require('node:assert/strict')
const http = require('node:http')
const fs = require('node:fs')
const path = require('node:path')

;(async () => {
  const { createMockServer } = await import('./mock-server.mjs')
  const mock = await createMockServer({ port: 0, groups: 3, nodes: 7, connections: 6 })
  const root = path.resolve(__dirname, '../webroot')
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://localhost')
    const file = path.resolve(root, '.' + (url.pathname === '/' ? '/index.html' : url.pathname))
    if (!file.startsWith(root + '/') || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
      res.writeHead(404)
      res.end()
      return
    }
    res.setHeader(
      'Content-Type',
      { '.css': 'text/css', '.js': 'text/javascript', '.html': 'text/html', '.svg': 'image/svg+xml' }[
        path.extname(file)
      ] || 'application/octet-stream',
    )
    fs.createReadStream(file).pipe(res)
  })
  await new Promise((r) => server.listen(0, '127.0.0.1', r))
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || '/usr/bin/google-chrome',
    args: ['--no-sandbox'],
  })
  try {
    const page = await browser.newPage({ viewport: { width: 393, height: 852 }, locale: 'zh-CN' })
    page.setDefaultTimeout(10000)
    const errors = []
    page.on('pageerror', (e) => {
      console.error(e.message)
      errors.push(e.message)
    })
    await page.route('**/*', (route) =>
      route.request().url().startsWith('http://127.0.0.1:') ? route.continue() : route.abort(),
    )
    await page.addInitScript((port) => {
      window.ksu = {
        exec(command, opts, callback) {
          const args = command.split(' ')
          const stopped = sessionStorage.getItem('stopped')
          if (args[1] === 'hotspot') {
            if (!['on','off','status'].includes(args[2])) throw Error('invalid hotspot operation')
            if (args[2] !== 'status') sessionStorage.setItem('hotspot', args[2])
            return window[callback](0, sessionStorage.getItem('hotspot') || 'off', '')
          }
          if (args[1] === 'profile')
            return window[callback](
              0,
              'core=clash\npid=' +
                (stopped ? '0' : '3201') +
                '\nmode=enhance\nfilter=blacklist\nipv6=true\nnetwork=false\nrss=93220\nport=' +
                port +
                '\nstale=false\n',
              '',
            )
          if (args[1] === 'options')
            return window[callback](
              0,
              JSON.stringify({
                clash: {
                  selected: sessionStorage.getItem('selected') || 'main.yaml',
                  files: ['main.yaml', 'travel.yaml'],
                },
                ssids: ['Home'],
                redir_port: '9797',
                tproxy_port: '9898',
                interva_update: '0 0 * * *',
              }),
              '',
            )
          if (args[1] === 'apps')
            return window[callback](0, '+com.example.app\ncom.example.app\ncom.example.browser', '')
          if (args[1] === 'apply') {
            const raw = Uint8Array.from(args[2].match(/../g), (b) => parseInt(b, 16))
            const form = JSON.parse(new TextDecoder().decode(raw))
            sessionStorage.setItem('selected', form.file)
            sessionStorage.setItem('saved', JSON.stringify(form))
          } else if (args[1] === 'filter') sessionStorage.setItem('filter', args.slice(2).join(' '))
          else if (args[1] === 'stop') sessionStorage.setItem('stopped', '1')
          else if (args[1] === 'start') sessionStorage.removeItem('stopped')
          else throw Error('Unexpected command')
          return window[callback](0, '', '')
        },
      }
    }, mock.port)
    await page.goto('http://127.0.0.1:' + server.address().port + '/')
    await page.waitForSelector('#rp-open')
    await page.waitForTimeout(1200)
    await page.getByText('Group-000', { exact: false }).first().waitFor()
    if (process.env.UPDATE_PREVIEWS)
      await page.screenshot({ path: path.resolve(__dirname, '../docs/proxy-preview.png') })
    await page.click('#rp-hotspot')
    await page.getByRole('button',{name:'开启热点'}).click()
    await page.waitForSelector('#rp-hotspot[aria-pressed=true]')
    await page.click('#rp-hotspot')
    await page.getByText(/连接此热点的设备将断网/).waitFor()
    await page.getByRole('button',{name:'关闭热点'}).click()
    await page.waitForSelector('#rp-hotspot[aria-pressed=false]')
    await page.click('#rp-open')
    await page.selectOption('#rp-config', 'travel.yaml')
    assert.equal(await page.inputValue('#rp-config'), 'travel.yaml')
    await page.waitForTimeout(420)
    if (process.env.UPDATE_PREVIEWS)
      await page.screenshot({ path: path.resolve(__dirname, '../docs/webui-preview.png') })
    const dialog = page.locator('dialog[open]')
    const clickButton = (name) => dialog.getByRole('button', { name, exact: true }).click()
    const reloadAfter = async (name, { close = true } = {}) => {
      // The app uses a Vite SPA shell. A module-control action can reload the
      // document before Playwright subscribes to DOMContentLoaded, and Chrome
      // may keep the shell alive while async chunks finish loading. Wait for
      // the stable app marker instead of racing a document lifecycle event.
      await clickButton(name)
      await page.waitForSelector('#rp-open')
      await page.waitForTimeout(250)
      const openDialog = page.locator('dialog[open]')
      if (close && await openDialog.count()) {
        const close = openDialog.getByRole('button', { name: '关闭', exact: true })
        if (await close.count()) await close.click()
      }
    }
    await dialog.getByPlaceholder('每行一个 Wi-Fi 名称').fill('Home\n客厅 Wi-Fi')
    await clickButton('保存配置')
    await clickButton('取消')
    assert.equal(await page.evaluate(() => sessionStorage.getItem('saved')), null)
    await clickButton('保存配置')
    await reloadAfter('确认')
    await page.locator('#rp-open').getByText('travel.yaml').waitFor()
    const saved = await page.evaluate(() => JSON.parse(sessionStorage.getItem('saved')))
    assert.deepEqual(saved.ssids, ['Home', '客厅 Wi-Fi'])
    assert.equal(saved.mode, 'enhance')
    assert.equal(saved.ipv6, 'true')
    await page.click('#rp-open')
    await clickButton('应用分流')
    await page.getByText('com.example.browser').waitFor()
    await dialog.getByLabel('com.example.browser').check()
    await clickButton('保存名单')
    await reloadAfter('确认')
    assert.equal(
      await page.evaluate(() => sessionStorage.getItem('filter')),
      'blacklist com.example.app com.example.browser',
    )
    await page.getByText('Group-000', { exact: false }).first().waitFor()
    for (const title of ['概览', '连接', '日志', '规则', '设置', '代理']) {
      await page.locator('nav button').filter({ hasText: title }).first().click()
      await page.waitForTimeout(300)
    }
    await page.setViewportSize({ width: 320, height: 690 })
    await page.emulateMedia({ colorScheme: 'dark' })
    assert(await page.evaluate(() => document.body.scrollWidth <= 320))
    await page.click('#rp-power')
    await reloadAfter('确认', { close: false })
    await page.locator('dialog[open]').getByText('服务已停止').waitFor()
    await page.locator('dialog[open]').getByRole('button', { name: '服务配置', exact: true }).click()
    assert.equal(await page.inputValue('#rp-config'), 'travel.yaml')
    assert(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth))
    await dialog.getByRole('button', { name: '关闭', exact: true }).click()
    await page.click('#rp-open')
    await clickButton('Wi-Fi 热点 管理')
    await page.getByRole('button',{name:'开启热点'}).click()
    await page.waitForSelector('#rp-hotspot[aria-pressed=true]')
    await reloadAfter('启动服务')
    await page.locator('#rp-open').getByText('travel.yaml').waitFor()
    await page.getByText('Group-000', { exact: false }).first().waitFor()
    assert.deepEqual(errors, [])
    console.log('Dashboard and module controls passed')
  } finally {
    await browser.close()
    server.close()
    await mock.close()
  }
})()
