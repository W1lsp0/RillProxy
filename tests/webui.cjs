const {chromium} = require("playwright-core")
const assert = require('node:assert/strict')
const http=require('node:http')
const fs=require('node:fs')
const path=require('node:path')

;(async()=>{
 const {createMockServer}=await import('./mock-server.mjs')
 const mock=await createMockServer({port:0,groups:3,nodes:7,connections:6})
 const root=path.resolve(__dirname,'../webroot')
 const server=http.createServer((req,res)=>{
   const url=new URL(req.url,'http://localhost')
   const file=path.resolve(root,'.'+(url.pathname==='/'?'/index.html':url.pathname))
   if(!file.startsWith(root+'/')||!fs.existsSync(file)||!fs.statSync(file).isFile()){res.writeHead(404);res.end();return}
   res.setHeader('Content-Type',({'.css':'text/css','.js':'text/javascript','.html':'text/html','.svg':'image/svg+xml'})[path.extname(file)]||'application/octet-stream')
   fs.createReadStream(file).pipe(res)
 })
 await new Promise(r=>server.listen(0,'127.0.0.1',r))
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/usr/bin/google-chrome',args:['--no-sandbox']})
 try{
   const page=await browser.newPage({viewport:{width:393,height:852},locale:'zh-CN'})
   page.setDefaultTimeout(5000)
   const errors=[]
   page.on('pageerror',e=>{console.error(e.message);errors.push(e.message)})
   await page.route('**/*',route=>route.request().url().startsWith('http://127.0.0.1:')?route.continue():route.abort())
   await page.addInitScript(port=>{
     window.ksu={exec(command,opts,callback){
       const args=command.split(' ')
       if(args[1]==='profile')return window[callback](0,'core=clash\npid=3201\nmode=enhance\nfilter=blacklist\nipv6=true\nnetwork=false\nrss=93220\nport='+port+'\nstale=false\n','')
       if(args[1]==='options')return window[callback](0,JSON.stringify({clash:{selected:'main.yaml',files:['main.yaml','travel.yaml']},ssids:['Home'],redir_port:'9797',tproxy_port:'9898',interva_update:'0 0 * * *'}),'')
       if(args[1]==='apps')return window[callback](0,'+com.example.app\ncom.example.app\ncom.example.browser','')
       throw Error('Unexpected command')
     }}
   },mock.port)
   await page.goto('http://127.0.0.1:'+server.address().port+'/')
   await page.waitForSelector('#rp-open')
   await page.waitForTimeout(1200)
   console.log(await page.locator('body').innerText().then(t=>t.slice(0,170)))
   await page.screenshot({path:path.resolve(__dirname,'../docs/proxy-preview.png')})
   await page.click('#rp-open')
   await page.selectOption('#rp-config','travel.yaml')
   assert.equal(await page.inputValue('#rp-config'),'travel.yaml')
   await page.waitForTimeout(420)
   await page.screenshot({path:path.resolve(__dirname,'../docs/webui-preview.png')})
   await page.getByRole('button',{name:'应用分流'}).click()
   await page.getByText('com.example.browser').waitFor()
   await page.locator('dialog[open] button[aria-label="关闭"]').click()
   await page.getByText('Group-000',{exact:false}).first().waitFor()
   for (const title of ['概览','连接','日志','规则','设置','代理']){
     await page.locator('nav button').filter({hasText:title}).first().click()
     await page.waitForTimeout(300)
   }
   await page.setViewportSize({width:320,height:690})
   await page.emulateMedia({colorScheme:'dark'})
   assert(await page.evaluate(()=>document.body.scrollWidth<=320))
   assert.deepEqual(errors,[])
   console.log('Dashboard and module controls passed')
 }finally{await browser.close();server.close();await mock.close()}
})()
