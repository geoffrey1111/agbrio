import {PwaInstallGuide} from '../workbench/ConnectionGuides';
import {useEffect,useMemo,useRef,useState,type ReactNode} from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import {ArrowLeft,ArrowRight,Check,Circle,Copy,ExternalLink,LoaderCircle,TriangleAlert} from 'lucide-react';
import qrcode from 'qrcode-generator';
import {t,getLanguage,useLanguage} from '../../i18n';
import {BrandMark} from '../workbench/BrandMark';
import {claudeManualConnectionInstructions} from '../workbench/claudeConnectionInstructions';
import type {FirstRunApi} from './firstRunApi';
import {appliedAgents,isLead,nameOf,rememberApplied,rulesWritten,type FoundAgent,type RulesRow} from './agentSetup';
import {AgentPicker} from './AgentPicker';
import {RulesTargets} from './RulesTargets';
import {useConnectAgents} from './useConnectAgents';
import {HarnessPicker} from './HarnessPicker';
import {agentRules,readHarness,writeHarness} from './starterHarness';
import {SetupTeamMap,type TeamNode} from './SetupTeamMap';
import {TeamStep,useSetupTeam} from './TeamStep';
import {SETUP_AGENTS,agentName,phaseOf,requestSetupLanding,setupPhases,hostedRenewalRequired,nextSetupStep,phoneReady,remoteReady,setupPlan,setupStorage,writeSetupPreference,type SetupAgent,type SetupPreference,type SetupSnapshot,type SetupStep} from './firstRunModel';
import './first-run.css';

export function phoneUrl(origin?:string|null){try{const u=new URL(origin??'');return u.protocol==='https:'&&!u.username&&!u.password&&!u.search&&!u.hash&&u.pathname==='/'?new URL('/mobile',u.origin).href:null;}catch{return null;}}
function PhoneQr({url}:{url:string}){const image=useMemo(()=>{const qr=qrcode(0,'M');qr.addData(url);qr.make();const size=qr.getModuleCount();let path='';for(let y=0;y<size;y++)for(let x=0;x<size;x++)if(qr.isDark(y,x))path+=`M${x+4},${y+4}h1v1h-1z`;return {size:size+8,path};},[url]);return <svg className="first-run-qr" viewBox={`0 0 ${image.size} ${image.size}`} role="img" aria-label={t('手机扫码打开 Starling')}><rect width={image.size} height={image.size} fill="#fff"/><path d={image.path} fill="#111"/></svg>;}
/** Isolated preview only: explanatory copy; never a source of connection facts. */
export type FirstRunPreview={description?:(step:SetupStep)=>string|undefined};
const headings:Record<SetupStep,string>={CHOOSE:'一个人，也能带一支 AI 团队',CONNECT:'一次连好',RULES:'所有 Agent 守同一套规范',TEAM:'聊几句，团队就搭好了',PHONE:'绑定手机',DONE:'团队搭好了'};
const detail:Record<SetupStep,string>={CHOOSE:'你只打开一个主 Agent，说想要什么。其他 Agent 由它通过 Starling 派活、验收。',CONNECT:'按一次就行，Starling 会替你装好、登录好。',RULES:'会写进每个 Agent 自己的规范文件，新开的对话都会照着做。',TEAM:'在你的主 Agent 里聊，Starling 不用一直开着看。',PHONE:'出门也能看进度、回消息。',DONE:'把第一件事交给管理对话。'};
export function FirstRunWizard({api,initial={},preference,storage=setupStorage,onExit,companion,preview}:{api:FirstRunApi;preview?:FirstRunPreview;companion?:(step:SetupStep)=>ReactNode;initial?:SetupSnapshot;preference?:SetupPreference|null;storage?:Pick<Storage,'setItem'>;onExit:(disposition:'SKIPPED'|'COMPLETED',agents:SetupAgent[])=>void}){
 useLanguage();
 const startAgents=preference?.agents??[];const [extras,setExtras]=useState<string[]>(preference?.extras??[]),[found,setFound]=useState<FoundAgent[]|null>(null),[targets,setTargets]=useState<RulesRow[]>([]);const [chosenManager,setChosenManager]=useState<SetupAgent|null>(preference?.manager??null),[harness,setHarness]=useState(readHarness),[cliPath,setCliPath]=useState<string|null>(null);
 const [agents,setAgents]=useState<SetupAgent[]>(startAgents),[step,setStep]=useState<SetupStep>(preference&&setupPlan().includes(preference.step)?preference.step:'CHOOSE'),[data,setData]=useState<SetupSnapshot>(initial),[busy,setBusy]=useState(false),[error,setError]=useState(''),[reviewRequired,setReviewRequired]=useState(!!preference?.needsCheck&&preference.needsCheck===preference.step);
 const [mode,setMode]=useState<'FREE'|'EXISTING'>('FREE'),[origin,setOrigin]=useState(''),[pair,setPair]=useState<{code:string;expiresAt:number}|null>(null),[homeCode,setHomeCode]=useState<{code:string;expiresAt:number}|null>(null),[now,setNow]=useState(Date.now());
 const [copyFailed,setCopyFailed]=useState<string>('');
 const pending=useRef(false),mounted=useRef(true),readRevision=useRef(0),latest=useRef(data),title=useRef<HTMLHeadingElement>(null),pairIssued=useRef(false);
 const touched=useRef(false),direction=useRef<'back'|undefined>(undefined),managerAgent=chosenManager&&agents.includes(chosenManager)?chosenManager:SETUP_AGENTS.find(agent=>agents.includes(agent))??null;
 const team=useSetupTeam({api,agents,managerAgent,active:step==='TEAM',watching:step==='TEAM'||step==='PHONE'||step==='DONE',harness,cliPath,skillReady:targets.some(row=>row.id===managerAgent&&row.skills==='CURRENT'),setError});
 const plan=setupPlan(),mobile=phoneUrl(data.origin),pairExpired=!!pair&&pair.expiresAt<=now/1000,readyPhone=(data.devices?.length??0)>0,remote=!!mobile&&remoteReady(data);
 latest.current=data;
 function accept(next:SetupSnapshot){if(!mounted.current)return;setData(old=>({...old,...Object.fromEntries(Object.entries(next).filter(([,v])=>v!==undefined))}));}
 async function refresh(){const ticket=++readRevision.current;const next=await api.snapshot(agents);if(ticket!==readRevision.current)return latest.current;accept(next);return {...latest.current,...Object.fromEntries(Object.entries(next).filter(([,v])=>v!==undefined))} as SetupSnapshot;}
 function go(target:SetupStep){if(!mounted.current)return;setError('');setCopyFailed('');setReviewRequired(false);direction.current=plan.indexOf(target)<plan.indexOf(step)?'back':undefined;setStep(target);}
 function next(snapshot=latest.current){go(nextSetupStep(plan,step,snapshot));}
 useEffect(()=>{mounted.current=true;const ticket=++readRevision.current;void api.snapshot(agents).then(s=>{if(mounted.current&&ticket===readRevision.current)accept(s);}).catch(()=>{});return()=>{mounted.current=false;};},[api]);
 useEffect(()=>{writeSetupPreference(storage,{version:1,disposition:'PENDING',agents,extras,...(managerAgent?{manager:managerAgent}:{}),step,...(busy||reviewRequired?{needsCheck:step}:{})});},[agents,extras,managerAgent,step,busy,reviewRequired,storage]);
 useEffect(()=>{let live=true;void api.cliPath?.().then(path=>{if(live)setCliPath(path);}).catch(()=>{});return()=>{live=false;};},[api]);
 // The talk only works once the main app is connected, so skipping that is said again where it matters.
 const sawConnect=useRef(false);if(step==='CONNECT')sawConnect.current=true;
 const chosen=[...agents,...extras];
 const link=useConnectAgents({api,agents,active:step==='CONNECT',read:refresh,accept});
 function acceptFound(rows:FoundAgent[]){if(!mounted.current)return;setFound(rows);const here=rows.filter(row=>row.installed).map(row=>row.id);
  // Everything found is ticked the first time; later scans only drop what is gone.
  const first=!touched.current&&!startAgents.length;setAgents(old=>SETUP_AGENTS.filter(id=>here.includes(id)&&(first||old.includes(id))));setExtras(old=>here.filter(id=>!isLead(id)&&id!=='NODE'&&(first||old.includes(id))));}
 const scan=async()=>{if(!api.setup)throw Error('SETUP_READ_UNAVAILABLE');acceptFound(await api.setup.scan());};
 // Coming back to a started setup goes straight to the list.
 useEffect(()=>{if(startAgents.length&&step==='CHOOSE')void scan().catch(()=>{});},[]);
 const rules=useMemo(()=>agentRules(harness,cliPath),[harness,cliPath]),chosenKey=chosen.join();
 useEffect(()=>{if(step!=='RULES'&&step!=='TEAM'||!api.setup)return;let live=true;void api.setup.rules(rules).then(rows=>{if(live&&!pending.current)setTargets(rows.filter(row=>chosen.includes(row.id)));}).catch(()=>{});return()=>{live=false;};},[step,api,rules,chosenKey]);
 useEffect(()=>{writeHarness(harness);},[harness]);
 useEffect(()=>{title.current?.focus({preventScroll:true});},[step]);
 // Observable facts advance the screen without asking the owner to prove them.
 useEffect(()=>{if(step!=='PHONE')return;let live=true,reading=false;const clock=setInterval(()=>setNow(Date.now()),1000);const poll=setInterval(()=>{if(document.hidden||pending.current||reading)return;reading=true;const ticket=readRevision.current;const read=api.devices?api.devices().then(devices=>({devices})):api.snapshot(agents);void read.then(s=>{if(live&&mounted.current&&ticket===readRevision.current)accept(s);}).catch(()=>{}).finally(()=>{reading=false;});},3000);return()=>{live=false;clearInterval(clock);clearInterval(poll);};},[step,api]);
 useEffect(()=>{if(step!=='PHONE'){pairIssued.current=false;return;}if(!remote||readyPhone||pair||pairIssued.current||pending.current)return;pairIssued.current=true;void issuePair().catch(()=>{});},[step,remote,readyPhone,pair]);
 async function copy(text:string,key:string){try{await (api.copyText?api.copyText(text):navigator.clipboard.writeText(text));setCopyFailed('');return true;}catch{setCopyFailed(key);setError(t('复制未成功，请选中下面的内容手动复制。'));return false;}}
 async function issuePair(){const value=await api.pairCode();if(!/^\d{6}$/.test(value.code)||value.expiresAt<=Date.now()/1000)throw Error('SETUP_NOT_READY');if(mounted.current){setPair(value);setNow(Date.now());}}
 /** Every chosen app gets the same rules. A section the owner edited by hand is kept as it is. */
 async function writeRules(){
  const kept=targets.filter(row=>row.state==='EDITED').map(row=>row.id);
  if(api.setup){
   const rows=await api.setup.applyRules(chosen.filter(id=>!kept.includes(id)),rules);if(!mounted.current)return;
   setTargets(old=>[...rows,...old.filter(row=>kept.includes(row.id))].sort((a,b)=>chosen.indexOf(a.id)-chosen.indexOf(b.id)));
   rememberApplied([...appliedAgents(),...rows.filter(rulesWritten).map(row=>row.id)]);
   const failed=rows.filter(row=>!rulesWritten(row)&&row.state!=='UNSUPPORTED');
   if(failed.length){setError(t('{0} 没有写进去，其他的已经好了。',failed.map(row=>nameOf(row.id)).join('、')));return;}
  }
  next();
 }
 async function act(){if(pending.current)return;++readRevision.current;pending.current=true;setBusy(true);setError('');try{
  if(step==='CHOOSE'){if(!found){await scan();return;}const snap=await refresh();go(nextSetupStep(plan,'CHOOSE',snap));}
  else if(step==='CONNECT'){if(link.done){next(await refresh());return;}await link.run();}
  else if(step==='RULES')await writeRules();
  else if(step==='PHONE'){
   let snap=await refresh();if(phoneReady(snap)){next(snap);return;}
   if(!phoneUrl(snap.origin)||!remoteReady(snap)){
    if(!snap.hosted&&!phoneUrl(snap.origin)){setError(t('连接服务状态暂时不可用，请稍后检查。'));return;}
    if(reviewRequired){if(snap.origin)await api.retryConnection();snap=await refresh();if(!phoneUrl(snap.origin)||!remoteReady(snap)){setError(t('连接结果还不能确认，请稍后检查；不会更换连接地址。'));return;}setReviewRequired(false);}
    else{if(phoneUrl(snap.origin)&&!hostedRenewalRequired(snap)){await api.retryConnection();}else if(mode==='FREE'&&snap.hosted?.available){if(!api.connect)throw Error('SETUP_NOT_READY');await api.connect();}else if(mode==='EXISTING'){const url=phoneUrl(origin);if(!url)throw Error('SETUP_HTTPS_REQUIRED');await api.configure(new URL(url).origin);}else throw Error('SETUP_REMOTE_CHOICE');snap=await refresh();if(!phoneUrl(snap.origin)||!remoteReady(snap)){setReviewRequired(true);setError(t('地址已保存，正在等待连接可用。点击检查连接结果即可。'));return;}}
    if((snap.devices?.length??0)>0){next(snap);return;}
   }
   if(!pair||pairExpired){pairIssued.current=true;await issuePair();}
   else setError(t('还没有收到手机登录。请在手机登录页输入配对码，收到后这里会自动更新。'));
  }
  else if(step==='TEAM'){if(team.built){next();return;}if(await team.run(reviewRequired))next();}
  else if(step==='DONE'){writeSetupPreference(storage,{version:1,disposition:'COMPLETED',agents,extras,...(managerAgent?{manager:managerAgent}:{}),step});requestSetupLanding();onExit('COMPLETED',agents);}
 }catch(reason){const code=String(reason);if(code.includes('HOSTED_CAPACITY')){setReviewRequired(false);setError(t('服务器暂时繁忙，请稍后重试。'));}else if(code.includes('UNCONFIRMED')||code.includes('UNCERTAIN')||code.includes('ACK_UNKNOWN')||step==='PHONE'&&!remote&&!code.includes('SETUP_')){setReviewRequired(true);setError(t('操作结果尚未确认，请先检查当前状态，不会自动重复执行。'));}else if(code.includes('MANAGEMENT_ZONE_LIMIT'))setError(t('管理区已经达到上限，请先删掉不用的。'));else if(code.includes('MANAGEMENT_'))setError(t('对话刚刚有变化，列表已刷新，请再点一次。')),team.refresh();else if(code.includes('UAC_CANCELLED'))setError(t('已取消 Windows 授权，本步骤尚未完成。需要时再点一次，系统会重新请求确认。'));else if(code.includes('SETUP_HTTPS_REQUIRED'))setError(t('请填写已部署到这台电脑的 HTTPS 连接地址。'));else if(code.includes('SETUP_REMOTE_CHOICE'))setError(t('请选择免费连接或已有连接地址。'));else setError(t('这一步尚未完成。请检查客户端或网络后重试，也可稍后从设置继续。'));}finally{pending.current=false;if(mounted.current)setBusy(false);}}

 const needsRemote=step==='PHONE'&&!remote;
 const phoneLabel=remote&&readyPhone?'继续':needsRemote?(!data.hosted&&!mobile?'检查连接服务':reviewRequired?'检查连接结果':mobile&&!hostedRenewalRequired(data)?'检查手机连接地址':mode==='FREE'?'免费连接作者服务器':'使用这个地址'):!pair||pairExpired?'生成配对码':'检查手机是否已连接';
 const action=step==='CHOOSE'?found?t('用这 {0} 个，继续',chosen.length):'开始查找':step==='CONNECT'?link.done?'继续':link.tried?'再连一次':'一键连接':step==='RULES'?'就用这套':step==='PHONE'?phoneLabel:step==='TEAM'?team.built?'继续':team.action:'进入管理区';
 const disabled=busy||step==='CHOOSE'&&!!found&&!agents.length||step==='TEAM'&&!team.built&&team.disabled||needsRemote&&!reviewRequired&&(!mobile||hostedRenewalRequired(data))&&(mode==='EXISTING'&&!origin.trim());
 const position=plan.indexOf(step),phase=phaseOf(step),phases=setupPhases,phaseAt=phases.findIndex(([id])=>id===phase);
 const skip=()=>{go(nextSetupStep(plan,step,latest.current));};
 const placeholder=(agent:SetupAgent):TeamNode=>({id:`${agent==='CODEX'?'':agent==='CLAUDE_CODE'?'claude_code:':'antigravity:'}starling-${agent}`,label:agentName[agent],agent});
 const talking=!team.built&&team.talking;
 const description=preview?.description?.(step)??(step==='CHOOSE'&&found?found.some(row=>row.installed&&row.id!=='NODE')?'勾选你平时会用的，再选一个当主 Agent。以后你只打开它。':'先下载一个，装好会自动出现在这里。':step==='PHONE'&&remote&&!readyPhone?'用手机相机扫码，再输入配对码。':step==='DONE'&&!team.built?talking?'把那边的问题答完，搭好后会出现在管理区。':'随时可以在管理区里新建团队。':step==='TEAM'&&managerAgent?team.mode==='PICK'?'选好谁当管理、谁来执行。':t('在 {0} 里聊，和你平时用它一样。',agentName[managerAgent]):detail[step]);
 const count=found?.filter(row=>row.installed&&row.id!=='NODE').length??0;
 const heading=step==='CHOOSE'&&found?count?t('找到 {0} 个 Agent',count):t('还没有找到 Agent'):step==='CONNECT'?t('一次连好 {0} 个 Agent',agents.length):t(step==='DONE'&&!team.built?talking?'团队正在搭':'可以开始用了':headings[step]);

 return <Dialog.Root open onOpenChange={open=>{if(!open&&!pending.current){writeSetupPreference(storage,{version:1,disposition:'SKIPPED',agents,extras,step});onExit('SKIPPED',agents);}}}><Dialog.Portal><Dialog.Overlay className="first-run-overlay"/><Dialog.Content className="first-run-shell" aria-describedby="first-run-description" onEscapeKeyDown={e=>{if(pending.current)e.preventDefault();}} onPointerDownOutside={e=>e.preventDefault()}>
  <header className="first-run-top"><strong><BrandMark size={26}/>Starling{preview&&<small className="first-run-preview-badge">{t('交互预览')}</small>}</strong>{phase&&<ol className="first-run-phases" aria-label={t('第 {0} 步，共 {1} 步',phaseAt+1,phases.length)}>{phases.map(([id,label],index)=><li key={id} aria-current={id===phase?'step':undefined} data-state={index<phaseAt?'DONE':index===phaseAt?'ACTIVE':'TODO'}><i aria-hidden>{index<phaseAt?<Check size={12}/>:index+1}</i><span>{t(label)}</span></li>)}</ol>}<Dialog.Close className="first-run-skip" disabled={busy}>{t(step==='DONE'?'关闭':'跳过引导')}</Dialog.Close></header>
  <main className="first-run-content"><div className="first-run-body" data-step={step} data-intro={step==='CHOOSE'&&!found||undefined} data-from={direction.current} key={step}><Dialog.Title asChild><h1 ref={title} tabIndex={-1}>{heading}</h1></Dialog.Title><Dialog.Description id="first-run-description">{t(description)}</Dialog.Description>
   {step==='CHOOSE'&&!found&&<p className="first-run-hint first-run-promise">{t('只检查有没有安装、有没有登录，不读你的对话内容。')}</p>}
   {step==='CHOOSE'&&found&&api.setup&&<div className="first-run-pair"><AgentPicker api={api.setup} found={found} onFound={acceptFound} picked={chosen} lead={managerAgent} onLead={setChosenManager} onToggle={(id,on)=>{touched.current=true;if(isLead(id))setAgents(old=>SETUP_AGENTS.filter(item=>item===id?on:old.includes(item)));else setExtras(old=>on?[...old.filter(item=>item!==id),id]:old.filter(item=>item!==id));}}/>
    <div className="first-run-aside"><SetupTeamMap manager={managerAgent?placeholder(managerAgent):null} members={agents.filter(agent=>agent!==managerAgent).map(placeholder)} emptyManager={t('主 Agent')}/>{!agents.length&&<p className="first-run-later">{t('主 Agent 要从 Claude Code、Codex、Antigravity 里选一个。')}</p>}</div></div>}
   {step==='CONNECT'&&<><ul className="connect-list">{agents.map(agent=>{const row=link.links[agent],state=row?.state??'TODO';return <li key={agent} data-state={state}>{state==='DONE'?<Check size={18} aria-hidden/>:state==='RUNNING'?<LoaderCircle size={18} className="v4-progress-spinner" aria-hidden/>:state==='TODO'?<Circle size={16} aria-hidden/>:<TriangleAlert size={18} aria-hidden/>}<span role={state==='FAILED'?'alert':'status'}><strong>{agentName[agent]}</strong><small>{row?.note??t(agent==='CLAUDE_CODE'?'装连接插件，登录 Starling':'确认已登录，能收到派活')}</small></span>
     {row?.fix==='LOGIN'&&api.setup&&<button type="button" className="first-run-copy" onClick={()=>void api.setup!.open(agent,false).catch(()=>{})}>{t('去登录')}</button>}</li>;})}
     {extras.length>0&&<li data-state="TODO"><Circle size={16} aria-hidden/><span><strong>{extras.map(nameOf).join('、')}</strong><small>{t('不用连接，下一步写入规范就能用 Starling')}</small></span></li>}</ul>
    {link.links.CLAUDE_CODE?.fix==='CONSENT'&&link.requests.length>0&&<div className="first-run-callout"><strong>{t('在浏览器里同意')}</strong>{link.requests.map(row=><p key={row.requestId} className="connect-request"><span>{row.clientName}</span><button type="button" className="first-run-text" onClick={()=>void link.openRequest(row.requestId).catch(()=>setError(t('授权页没有打开，请再点一次。')))}><ExternalLink size={14} aria-hidden/>{t('打开授权页')}</button></p>)}</div>}
    {link.links.CLAUDE_CODE?.fix==='MANUAL'&&<div className="first-run-callout"><strong>{t('手动连 Claude Code')}</strong><p>{t('在 Claude 桌面应用的 Code 对话里输入 /mcp，选 starling 登录。列表里没有它时，把接入指令复制过去发送。')}</p><button type="button" className="first-run-text" onClick={()=>void copy(claudeManualConnectionInstructions(link.endpoint??data.mcpUrl??null,getLanguage()),'MCP')}><Copy size={14} aria-hidden/>{t('复制接入指令')}</button>{copyFailed==='MCP'&&<textarea readOnly aria-label={t('手动复制接入指令')} value={claudeManualConnectionInstructions(link.endpoint??data.mcpUrl??null,getLanguage())} onFocus={e=>e.currentTarget.select()}/>}</div>}
    {agents.includes('CLAUDE_CODE')&&<details className="first-run-help"><summary>{t('会改动电脑上的哪些东西？')}</summary><p>{t('在 Claude Code 里装一个 starling-agents 插件，并在它的连接清单里加一条 starling，只指向这台电脑。原有的连接都保留，访问授权 30 天有效，设置里随时能撤销。')}</p></details>}</>}
   {step==='RULES'&&<HarnessPicker value={harness} onChange={setHarness} cliPath={cliPath} copy={false}>{targets.length>0&&<section className="harness-targets"><h2>{t('会写进这些 Agent')}</h2><RulesTargets rows={targets} busy={busy}/><p>{t('加在你原有规范的前面，原来的内容一个字不改；改之前先备份，设置里能一键撤掉。')}</p></section>}</HarnessPicker>}
   {step==='TEAM'&&managerAgent&&!team.built&&sawConnect.current&&link.links[managerAgent]?.state!=='DONE'&&<p className="first-run-callout team-unlinked" role="status"><span>{t('{0} 还没连好，先连上再聊。',agentName[managerAgent])}</span><button type="button" className="first-run-copy" onClick={()=>go('CONNECT')}>{t('去连接')}</button></p>}
   {step==='TEAM'&&managerAgent&&(team.built?<p className="first-run-success" role="status"><Check size={18} aria-hidden/>{t('{0} 已经建好',team.built.name)}</p>:<div className="first-run-pair"><TeamStep team={team} managerAgent={managerAgent} busy={busy} onCopy={text=>copy(text,'TEAM')}/><SetupTeamMap manager={team.preview.manager??(team.mode==='TALK'?placeholder(managerAgent):null)} members={team.preview.members} emptyManager={t('选一条')}/></div>)}

   {needsRemote&&!reviewRequired&&!!data.hosted&&(!mobile||hostedRenewalRequired(data))&&<div className="first-run-remote"><fieldset><legend>{t('选择连接方式')}</legend>{data.hosted.available&&<label><input type="radio" name="remote-mode" checked={mode==='FREE'} onChange={()=>setMode('FREE')}/>{t('免费使用作者服务器')}</label>}<label><input type="radio" name="remote-mode" checked={mode==='EXISTING'} onChange={()=>setMode('EXISTING')}/>{t('已有自己的连接地址')}</label></fieldset>{mode==='EXISTING'&&<label>{t('已部署的 HTTPS 地址')}<input type="url" inputMode="url" value={origin} onChange={e=>setOrigin(e.target.value)} placeholder="https://"/></label>}<p className="first-run-hint">{t('不用注册，也不用激活码。')}</p></div>}
   {step==='PHONE'&&remote&&!readyPhone&&<div className="first-run-phone">{mobile&&<PhoneQr url={mobile}/>}{preview&&<small>{t('演示二维码，请勿用真实手机扫描')}</small>}<output aria-label={t('一次性配对码')}>{pairExpired?t('已过期'):pair?.code??'——'}</output>{pair&&!pairExpired&&<small>{t('{0} 秒内有效 · 使用一次',Math.max(0,Math.ceil(pair.expiresAt-now/1000)))}</small>}{mobile&&<span className="first-run-phone-url">{mobile}</span>}<p className="first-run-waiting" role="status"><LoaderCircle size={15} className="v4-progress-spinner" aria-hidden/>{t('等待手机登录…')}</p></div>}
   {step==='PHONE'&&readyPhone&&remote&&<><p className="first-run-success" role="status"><Check size={18} aria-hidden/>{t('已收到手机登录')}{data.devices?.[0]?.label?` · ${data.devices[0].label}`:''}</p><p className="first-run-hint">{t('在手机的「对话」里打开一条，发句话试试。')}</p>
    <details className="first-run-help"><summary>{t('可选：添加到手机桌面并开启通知')}</summary><PwaInstallGuide expanded/><p>{t('从新图标打开后又要求登录？在这里生成新码，填到手机当前登录页；用过的码不能再用。')}</p><button type="button" className="first-run-text" disabled={busy} onClick={async()=>{if(pending.current)return;pending.current=true;setBusy(true);try{const value=await api.pairCode();if(!/^\d{6}$/.test(value.code)||value.expiresAt<=Date.now()/1000)throw Error('SETUP_NOT_READY');setHomeCode(value);setNow(Date.now());setError('');}catch{setError(t('暂时无法生成配对码，请检查电脑连接后重试。'));}finally{pending.current=false;setBusy(false);}}}>{t('生成新的手机登录码')}</button>{homeCode&&<output className="first-run-inline-code">{homeCode.expiresAt>now/1000?homeCode.code:t('已过期')}</output>}</details></>}

   {step==='DONE'&&<>
    {team.built&&<SetupTeamMap complete manager={team.built.manager} members={team.built.members} emptyManager=""/>}
    {team.built&&<ol className="first-run-start">
     {managerAgent&&<li><div><strong>{t('以后只打开 {0}',agentName[managerAgent])}</strong><small>{t('其他 Agent 由它通过 Starling 派活')}</small></div>{api.setup&&<button type="button" className="first-run-copy" onClick={()=>void api.setup!.open(managerAgent,false).catch(()=>setError(t('没有打开，请从开始菜单打开它。')))}>{t('打开')}</button>}</li>}
     <li><div><strong>{t('交代一件小事试试')}</strong><small>{t('例如：把这个文件夹里的文件按用途整理成一张表')}</small></div></li>
    </ol>}
    {(!link.done&&link.tried||!readyPhone)&&<p className="first-run-later">{t('还没做的，随时能在设置里补：{0}',[!link.done&&link.tried&&t('连接 Agent'),!readyPhone&&t('绑定手机')].filter(Boolean).join('、'))}</p>}</>}
   {companion?.(step)}
   {error&&<p className="first-run-error" role="alert">{error}</p>}
  </div></main><footer className="first-run-footer"><div>{step!=='CHOOSE'&&!busy&&<button type="button" className="first-run-back" onClick={()=>go(plan[Math.max(0,position-1)])}><ArrowLeft size={17}/>{t('上一步')}</button>}</div><div className="first-run-next-actions">{step!=='CHOOSE'&&!(step==='RULES'&&!error)&&step!=='DONE'&&!busy&&!(step==='TEAM'&&team.built)&&action!=='继续'&&<button type="button" className="first-run-back" onClick={skip}>{t('以后再说')}</button>}<button type="button" className="first-run-primary" disabled={disabled} onClick={()=>void act()}>{busy?<><LoaderCircle size={18} className="v4-progress-spinner"/>{t(step==='CHOOSE'&&!found?'正在查找…':step==='CONNECT'?'正在连接…':step==='RULES'?'正在写入…':'正在处理…')}</>:<>{t(action)}<ArrowRight size={18}/></>}</button></div></footer>
 </Dialog.Content></Dialog.Portal></Dialog.Root>;
}
