const {chromium}=require('playwright-core'),assert=require('assert');
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME || '/usr/bin/google-chrome',args:['--no-sandbox']})
try{
let page=await browser.newPage({viewport:{width:393,height:852}})
page.setDefaultTimeout(2000)
page.on('pageerror',console.error)
const url=require('node:url').pathToFileURL(require('node:path').resolve(__dirname,'../webroot/index.html')).href
await page.goto(url)
assert.equal(await page.textContent('#state'),'未连接')
await page.addInitScript(()=>{
let live=true, core='clash',mode='tproxy',network='false'
window.ksu={exec(command,opts,callback){
const args=command.split(' ')
if(args[1]==="apps") return window[callback](0,"+com.example.reader\ncom.example.reader\ncom.example.music","")
if(args[1]==='stop')live=false
if(args[1]==='start')live=true
const done=data=>window[callback](0,JSON.stringify(data),'')
const decode=()=>JSON.parse(new TextDecoder().decode(Uint8Array.from(args[2].match(/../g),v=>parseInt(v,16))))
if(args[1]==='options')return done({clash:{selected:'main.yaml',files:['main.yaml','backup.yaml']},xray:{selected:'test.json',files:['test.json']},ssids:[],tproxy_port:'9898',redir_port:'9797',interva_update:'0 0 * * *'})
if(args[1]==='apply'){const input=decode();core=input.core;mode=input.mode;network=input.network}
if(args[1]==='panel'){
 const input=decode()
 if(input.op==='read')return done({mode:'rule',log:'info',up:102400,down:2097152,connections:6,groups:[{name:'节点选择',kind:'Selector',now:'香港 01',nodes:[{name:'香港 01',delay:32},{name:'东京 02'}]}]})
 if(input.op==='delay')return done({delay:78})
 return done([])
}
if(command.includes('am start'))throw Error('Browser launch')
window[callback](0,command.startsWith('tail')?'Log test':('core='+core+'\nmode='+mode+'\nnetwork='+network+'\nipv6=false\nfilter=blacklist\npid='+(live?32147:0)+'\nrss='+(live?68500:0)+'\nport=9090\nstale=false\n'),'')
}}
})
await page.reload()
await page.waitForSelector('#dashboard:visible',{timeout:2000})
await page.screenshot({path:require('node:path').resolve(__dirname,'../docs/webui-preview.png'),fullPage:true})
await page.click('#dashboard')
await page.click('.entry .action >> nth=1')
assert.equal(await page.locator('.entry .action').nth(1).textContent(),'78 ms')
await page.screenshot({path:require('node:path').resolve(__dirname,'../docs/proxy-preview.png'),fullPage:true})
await page.click('[data-view="rules"]')
await page.fill('#content input','example')
await page.click('#content button')
await page.click('[data-tab="settings"]')
await page.selectOption('#config','backup.yaml')
assert.equal(await page.inputValue('#config'),'backup.yaml')
await page.click('[data-tab="home"]')
await page.click('#power')
await page.click('[data-tab="settings"]')
await page.selectOption('#core','xray')
assert.equal(await page.locator('#mode option').count(),1)
await page.click('#network')
await page.click('#save')
await page.click('[value="save"]'); await page.waitForTimeout(100)
assert.equal(await page.inputValue('#core'),'xray')
assert(await page.isChecked('#network'))
await page.click('[data-tab="apps"]'); await page.fill("#search","music"); await page.check("#list input"); await page.click("#apply"); await page.click('[value="save"]'); await page.waitForTimeout(100); await page.click('[data-tab="home"]')
await page.click('#power')
await page.click('#restart')
await page.click('[data-tab="logs"]')
assert.equal(await page.innerText('pre'),'Log test')
await page.setViewportSize({width:320,height:690})
await page.emulateMedia({colorScheme:'dark'})
await page.click('[data-tab="settings"]')
assert(await page.evaluate(()=>document.body.scrollWidth<=320))
console.log('OK')
}finally{await browser.close()}
})()
