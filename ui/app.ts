import {createIcons, LayoutDashboard, Blocks, ScrollText, Settings, RefreshCw, Power, RotateCw, ChevronDown, ChevronRight,Network} from "lucide"
createIcons({icons:{LayoutDashboard, Blocks, ScrollText, Settings,RefreshCw,Power,RotateCw,ChevronDown,ChevronRight,Network},attrs:{"aria-hidden":"true","stroke-width":"1.75"}})
declare global {
interface Window {
  ksu?: { exec(command: string, options: string, callback: string): void }
}
}
const $ = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s)!
const core = $<HTMLSelectElement>('#core'), mode = $<HTMLSelectElement>('#mode')
const ipv6 = $<HTMLInputElement>('#ipv6'), network = $<HTMLInputElement>('#network')
const power = $<HTMLButtonElement>('#power'), restart = $<HTMLButtonElement>('#restart')
const save = $<HTMLButtonElement>('#save'), dashboard = $<HTMLButtonElement>('#dashboard')
const fields = $<HTMLFieldSetElement>('fieldset')
const ctl = '/data/adb/rillproxy/scripts/rillproxy.control '
const modes: Record<string,string> = {tproxy:'TProxy',redirect:'Redirect',enhance:'Enhance',mixed:'Mixed',tun:'TUN'}
const cores: Record<string,string> = {clash:'Clash', 'sing-box':'sing-box', xray:'Xray', v2fly:'V2Fly', hysteria:'Hysteria'}
let busy = false, running = false, stale = false, loaded = false,  counter = 0

function exec(command: string): Promise<string> {
  return new Promise((resolve, reject) => {
    const name = 'rillproxy_cb_' + ++counter
    const cleanup = () => { clearTimeout(timer); Reflect.deleteProperty(window, name) }
    const timer = setTimeout(() => {
      cleanup()
      reject(new Error('执行超时，请刷新状态'))
    }, 60000)
    Reflect.set(window, name, (code:number,out:string,err:string) => {
      cleanup()
      if (+code === 0) resolve(out)
      else reject(new Error((err || out || '操作失败').trim().slice(-240)))
    })
    try { window.ksu!.exec(command, '{}', name) }
    catch (error) { cleanup(); reject(error) }
  })
}

function choices() {
  if (['xray','v2fly'].includes(core.value)) return ['tproxy']
  return Object.keys(modes).slice(0, core.value === 'hysteria' ? 3 : 5)
}
function updateModes() {
  const current = mode.value
  mode.replaceChildren(...choices().map(key => new Option(modes[key],key)))
  if (choices().includes(current)) mode.value = current
}
core.replaceChildren(...Object.entries(cores).map(([k,v]) => new Option(v,k)))
core.onchange = updateModes

function updateControls() {
  policy.disabled = apply.disabled = busy || !loaded || stale || !appsLoaded
  renderApps()
  power.disabled = busy || !loaded
  restart.disabled = busy || !running || !loaded
  fields.disabled = save.disabled = busy || stale || !loaded || !options
  document.querySelectorAll<HTMLFieldSetElement>("#advanced fieldset").forEach(f=>f.disabled=fields.disabled)
  save.hidden = stale || !loaded
  dashboard.hidden = !loaded || !running || !['clash','sing-box'].includes(selectedCore)
  $('#power span').textContent = stale ? '清理残留' : running ? '停止' : '启动'
  $('#hint').textContent = !loaded ? '' : stale ? '请先清理失效的进程记录和规则。' :
    running ? '保存后自动重启，切换失败时尝试恢复当前配置。' : '保存前会备份当前配置，启动时生效。'
}

async function profile() {
  const values = Object.fromEntries((await exec(ctl+'profile')).trim().split(/\r?\n/).map(line=>line.split('=')))
  if (!Object.keys(cores).includes(values.core) || !Object.keys(modes).includes(values.mode)) throw new Error('配置读取失败')
  loaded = true
  running = +values.pid > 0
  stale = values.stale === 'true'
  selectedCore = values.core
  $('.hero').classList.toggle('live',running)
  $('#state').textContent = running ? '运行中' : stale ? '异常退出' : '已停止'
  $('#subtitle').textContent = cores[values.core] + '  ·  ' + modes[values.mode]
  $('#pid').textContent = running ? values.pid : '—'
  $('#rss').textContent = +values.rss ? (+values.rss/1024).toFixed(1)+' MiB' : '—'
  $('#filter').textContent = values.filter.startsWith('white') ? '白名单' : '黑名单'
  $('#coreName').textContent = cores[values.core]
  $('#modeName').textContent = modes[values.mode]
  $('#ipState').textContent = values.ipv6==='true' ? '已开启':'已关闭'
  $('#wifiState').textContent = values.network==='true' ? '已开启':'已关闭'
  policy.value=values.filter.startsWith('white')?'whitelist':'blacklist'
  core.value = values.core
  updateModes()
  mode.value = values.mode
  ipv6.checked = values.ipv6 === 'true'
  network.checked = values.network === 'true'
  await loadOptions()
}

function notice(message: string) {
  $('#notice').textContent = message
  $('#notice').hidden = !message
}
async function logs() {
  const file=source.value==='core'?selectedCore+'.log':source.value==='network'?'netswitch.log':'runs.log'
  $('pre').textContent=(await exec('tail -n 80 /data/adb/rillproxy/run/'+file+' 2>/dev/null || true')).trim() || '暂无运行日志'
  $('#levelRow').hidden=true
  if(running && !dashboard.hidden) {
    const data=await api('read').catch(()=>null)
    if(data?.log){level.value=data.log; $('#levelRow').hidden=false}
  }
}
async function request(command = '', success = '') {
  if (busy) return
  if (!window.ksu?.exec) {
    $('#state').textContent = '未连接'
    $('#subtitle').textContent = '管理接口不可用'
    $('pre').textContent = '未连接设备'
    notice('请从支持 KernelSU 接口的模块管理器打开。')
    updateControls()
    return
  }
  busy = true
  updateControls()
  notice(command ? '正在执行，请稍候…' : '')
  let error = ''
  if (command) {
    try { await exec(command) } catch (e) { error = String(e) }
  }
  try {
    await profile()
    if (!$('#logs').hidden) await logs()
    if (!$('#proxy').hidden) await loadPanel()
    if (!$('#apps').hidden) await loadApps()
    notice(error || success)
  } catch (e) {
    loaded = false
    $('#state').textContent = '读取失败'
    notice(error || String(e))
  } finally {
    busy = false
    updateControls()
  }
}

$('#refresh').onclick = () => request()
power.onclick = () => request(ctl + (running || stale ? 'stop':'start'))
restart.onclick = () => request(ctl+'restart')
dashboard.onclick=()=> $('[data-tab="proxy"]').click()
$('#change').onclick=()=> $('[data-tab="settings"]').click()

const dialog=$<HTMLDialogElement>('dialog')
function confirmSave(command:string){
  $('dialog p').textContent=running?'保存后会自动重启代理。若启动失败，将尝试恢复之前的配置。':'将备份上一版配置，更改会在下次启动时生效。'
  dialog.returnValue=''
  dialog.onclose=()=>{if(dialog.returnValue==='save') request(ctl+command,'已保存')}
  dialog.showModal()
}
const policy=$<HTMLSelectElement>('#policy'), apply=$<HTMLButtonElement>('#apply')
const search=$<HTMLInputElement>('#search')
const selected=new Set<string>()
let packages:string[]=[], appsLoaded=false
async function loadApps(){
  appsLoaded=false
  updateControls()
  const lines=(await exec(ctl+'apps')).trim().split(/\r?\n/)
  selected.clear()
  const all=new Set<string>()
  for(const line of lines){
    const name=line.replace(/^\+/,'')
    if(!/^(?:\d+:)?[a-zA-Z0-9_]+(?:\.[a-zA-Z0-9_]+)+$/.test(name)) continue
    if(line.startsWith('+')) selected.add(name)
    all.add(name)
  }
  packages=[...all].sort((a,b)=>Number(selected.has(b))-Number(selected.has(a))||a.localeCompare(b))
  appsLoaded=true
  updateControls()
}
function describeFilter(){
  const action=policy.value==='blacklist'?'所选应用直连':'仅代理所选应用'
  $('#filterHint').textContent=action+' · 已选 '+selected.size+(running?'，保存时自动重启。':'')
}
function renderApps(){
  if($('#apps').hidden) return
  describeFilter()
  if(!appsLoaded){$('#list').textContent=loaded?'正在读取应用…':'未连接设备';return}
  const rows=packages.filter(name=>name.toLowerCase().includes(search.value.trim().toLowerCase())).map(name=>{
    const label=document.createElement('label'), title=document.createElement('span')
    title.textContent=name
    title.className='min-w-0 break-all font-mono text-xs'
    const input=document.createElement('input')
    input.type='checkbox'
    input.className='shrink-0'
    input.checked=selected.has(name)
    input.disabled=policy.disabled
    input.onchange=()=>{if(input.checked) selected.add(name); else selected.delete(name);describeFilter()}
    label.append(title,input)
    return label
  })
  $('#list').replaceChildren(...rows)
  if(!rows.length) $('#list').textContent='没有匹配的应用'
}
search.oninput=renderApps
policy.onchange=describeFilter
apply.onclick=()=>{
  if(!['blacklist','whitelist'].includes(policy.value)) return
  if(policy.value==='whitelist'&&!selected.size){notice('白名单至少选择一个应用');return}
  confirmSave(['filter',policy.value,...selected].join(' '))
}
document.querySelectorAll<HTMLButtonElement>('nav button').forEach(button => {
  button.onclick = () => {
    const tab=button.dataset.tab
    document.querySelectorAll('nav button').forEach(el => el.setAttribute('aria-pressed',String(el===button)))
    document.querySelectorAll<HTMLElement>('.page').forEach(el=>el.hidden=el.id!==tab)
    $('h1').textContent=tab==='home'?'RillProxy':button.textContent
    window.scrollTo(0,0)
    if(!loaded) {renderApps(); $('#content').textContent='未连接设备'; return}
    notice('')
    if(tab==='proxy') loadPanel()
    if(tab==='logs') logs().catch(e=>notice(String(e)))
    if(tab==='apps') renderApps()
    if(tab==='apps' && !appsLoaded) loadApps().catch(e=>notice(String(e)))
  }
})

function el<K extends keyof HTMLElementTagNameMap>(tag:K, text='', cls=''){
  const item=document.createElement(tag)
  item.className=cls
  item.textContent=text
  return item
}
function encode(data:unknown) {
  return Array.from(new TextEncoder().encode(JSON.stringify(data)),n=>n.toString(16).padStart(2,'0')).join('')
}
const config=$<HTMLSelectElement>('#config')
let selectedCore='',options:Record<string,any>|null=null
const settingsGroups:Record<string,Record<string,string>>={
  '透明代理端口':{tproxy_port:'TProxy',redir_port:'Redirect'},
  'Wi-Fi 策略':{use_module_on_wifi:'连接 Wi-Fi 时启用',use_module_on_wifi_disconnect:'断开 Wi-Fi 时启用',use_ssid_matching:'按 Wi-Fi 名称匹配',use_wifi_list_mode:'匹配方式',ssids:'Wi-Fi 名称，每行一个',inotify_log_enabled:'记录网络切换'},
  '定时更新':{run_crontab:'启用定时任务',update_geo:'更新 Geo 数据',update_subscription:'更新订阅',interva_update:'Cron 表达式'}
}
function files(){
  const data=options?.[core.value]
  config.replaceChildren(...(data?.files||[]).map((s:string)=>new Option(s,s)))
  if(data?.files.includes(data.selected))config.value=data.selected
  if(!config.length)config.add(new Option('该核心目录内没有配置文件',''))
}
core.onchange=()=>{updateModes();files()}
async function loadOptions(){
  options=null
  try{
    const opts=JSON.parse(await exec(ctl+'options'))
    if(!opts[core.value]?.files)throw Error('未读取到配置文件')
    options=opts
    files()
    $('#filename').textContent=opts[core.value].selected
    $('#advanced').replaceChildren()
    for(const [title,entries] of Object.entries(settingsGroups)){
      const details=el('details','','panel'), field=el('fieldset','','mt-6 flex min-w-0 flex-col gap-6')
      details.append(el('summary',title),field)
      for(const [key,label] of Object.entries(entries)){
        const row=el('label',label)
        let input:HTMLInputElement|HTMLSelectElement|HTMLTextAreaElement
        if(key==='ssids'){
          input=el('textarea','','field w-full font-mono')
          row.className='flex-col !items-start'
          input.value=opts.ssids.join('\n')
        }else if(key==='use_wifi_list_mode'){
          input=el('select','','w-1/2')
          input.replaceChildren(new Option('黑名单','blacklist'),new Option('白名单','whitelist'))
          input.value=opts[key]
        }else{
          input=el('input')
          if(key.endsWith('_port')||key==='interva_update'){
            input.className='field w-1/2 font-mono tabular-nums'
            if(key.endsWith('_port'))input.inputMode='numeric'
            input.value=opts[key]
          }else{
            input.type='checkbox'
            input.checked=opts[key]==='true'
          }
        }
        input.name=key
        row.append(input)
        field.append(row)
      }
      $('#advanced').append(details)
    }
  }catch(e){$('#filename').textContent='读取失败';$('#advanced').textContent=String(e)}
}
save.onclick=()=>{
  if(!config.value||!options)return notice('请先选择有效的配置文件')
  const data:Record<string,unknown>={core:core.value,mode:mode.value,file:config.value,ipv6:String(ipv6.checked),network:String(network.checked)}
  document.querySelectorAll<HTMLInputElement>('#advanced [name]').forEach(input=>{
    data[input.name]=input.type==='checkbox'?String(input.checked):input.name==='ssids'?input.value.split('\n').filter(Boolean):input.value
  })
  confirmSave('apply '+encode(data))
}
const source=$<HTMLSelectElement>('#source'),level=$<HTMLSelectElement>('#level')
const strategy=$<HTMLSelectElement>('#strategy'),content=$('#content')
let view='read',generation=0,ruleSearch=''
async function api(op:string,name='',extra:Record<string,string>={}){
  return JSON.parse(await exec(ctl+'panel '+encode({op,name,...extra})))
}
function bytes(n:number){
  if(n==null)return '—'
  let i=0
  while(n>=1024&&i<4){n/=1024;i++}
  return n.toFixed(i?1:0)+' '+['B','KiB','MiB','GiB','TiB'][i]
}
async function change(op:string,name:string,extra:Record<string,string>={}){
  notice('正在更新…')
  try{
    await api(op,name,extra)
    notice('已更新')
  }catch(e){notice(String(e))}
  if(!$('#proxy').hidden)await loadPanel()
  if(!$('#logs').hidden)await logs()
}
level.onchange=()=>change('log',level.value)
strategy.onchange=()=>change('mode',strategy.value)
source.onchange=()=>logs().catch(e=>notice(String(e)))
function entry(title:string,info:string,action?:string,fn?:()=>void){
  const row=el('div','','entry'), desc=el('div','','min-w-0 break-all')
  desc.append(el('p',title,'font-medium'),el('p',info,'muted mt-1 text-xs'))
  row.append(desc)
  if(action&&fn){
    const button=el('button',action,'action')
    button.onclick=fn
    row.append(button)
  }
  return row
}
type Group={name:string,now:string,kind:string,nodes:{name:string,delay:number}[]}
function renderGroup(g:Group,index:number){
  const card=el('details','','panel min-w-0'),summary=el('summary',g.name,'break-all')
  card.open=index===0
  summary.append(el('span',g.now||g.kind,'muted mt-1 block text-xs font-normal'))
  const tools=el('div','','mt-5 flex gap-3'), query=el('input','','field flex-1')
  query.placeholder='搜索节点'
  const all=el('button','本组测速','outline-btn px-3')
  tools.append(query,all)
  card.append(summary,tools)
  const tests:HTMLButtonElement[]=[]
  async function delay(button:HTMLButtonElement,name:string){
    button.disabled=true
    button.textContent='测试中'
    try{const data=await api('delay',name);button.textContent=data.delay?data.delay+' ms':'超时'}
    catch{button.textContent='超时'}
    finally{button.disabled=false}
  }
  for(const node of g.nodes){
    const row=el('div','','entry')
    const button=el('button',node.name,'min-w-0 flex-1 break-all py-1')
    button.setAttribute('aria-pressed',String(node.name===g.now))
    button.disabled=g.kind!=='Selector'
    button.onclick=()=>change('select',g.name,{node:node.name})
    const test=el('button',node.delay?node.delay+' ms':'测速','action')
    test.onclick=()=>delay(test,node.name)
    tests.push(test)
    row.append(button,test)
    card.append(row)
  }
  query.oninput=()=>tests.forEach((btn,i)=>btn.parentElement!.hidden=!g.nodes[i].name.toLowerCase().includes(query.value.toLowerCase()))
  all.onclick=async()=>{
    all.disabled=true
    const queue=tests.filter(b=>!b.parentElement!.hidden&&!b.disabled)
    await Promise.all([1,2,3].map(async()=>{
      while(card.isConnected&&queue.length){
        const btn=queue.shift()!
        await delay(btn,g.nodes[tests.indexOf(btn)].name)
      }
    }))
    all.disabled=false
  }
  content.append(card)
}
async function loadPanel(){
  const id=++generation
  content.textContent='正在读取本机核心…'
  $('#runtime').hidden=$('#sections').hidden=!running||dashboard.hidden
  if(!running||dashboard.hidden){content.textContent=running?'当前核心不提供 Clash API。':'启动代理后可管理节点。';return}
  try{
    const data=await api(view,view==='rules'?ruleSearch:'')
    if(id!==generation)return
    content.replaceChildren()
    if(view==='read'){
      strategy.value=data.mode||''
      strategy.disabled=!data.mode
      $('#up').textContent=bytes(data.up)
      $('#down').textContent=bytes(data.down)
      $('#count').textContent=data.connections??'—'
      data.groups.sort((a:Group,b:Group)=>Number(b.kind==='Selector')-Number(a.kind==='Selector')).forEach(renderGroup)
      if(!data.groups.length)content.textContent='当前配置没有策略组'
      return
    }
    if(view==='rules'){
      const form=el('form','','flex gap-3'),query=el('input','','field flex-1')
      query.value=ruleSearch
      query.placeholder='规则、域名或策略'
      form.append(query,el('button','查询','outline-btn px-4'))
      form.onsubmit=e=>{e.preventDefault();ruleSearch=query.value;loadPanel()}
      content.append(form,el('p','按匹配顺序显示前 200 条规则','muted text-xs'))
    }
    const list=el('div','','panel')
    for(const item of data){
      if(view==='connections')list.append(entry(item.host+':'+item.port,(item.chain||[]).join(' → ')+' · ↓ '+bytes(item.down)+' ↑ '+bytes(item.up),'断开',()=>change('close',item.id)))
      else if(view==='rules')list.append(entry(item.payload||item.type,item.type+' → '+item.proxy))
      else list.append(entry(item.name,(item.kind==='rules'?'规则':'节点')+' · '+(item.count??'—')+' · '+(item.updated||'').slice(0,16).replace('T',' '),'更新',()=>change('update',item.name,{kind:item.kind})))
    }
    if(!data.length)list.textContent=view==='sources'?'当前配置没有独立的订阅提供者':'暂无匹配记录'
    content.append(list)
  }catch(e){if(id===generation)content.textContent=String(e)}
}
document.querySelectorAll<HTMLButtonElement>('#sections button').forEach(button=>{
  button.onclick=()=>{
    view=button.dataset.view!
    document.querySelectorAll('#sections button').forEach(b=>b.setAttribute('aria-pressed',String(b===button)))
    loadPanel()
  }
})
request()
