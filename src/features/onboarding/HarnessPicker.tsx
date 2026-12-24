import {useEffect,useRef,useState,type ReactNode} from 'react';
import {Lock} from 'lucide-react';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {t,useLanguage} from '../../i18n';
import {CopyAction} from '../workbench/NativeReaderActions';
import {appliedAgents,desktopAgentSetup,hasAgentSetup,nameOf,rememberApplied,rulesWritten,syncRules,type AgentSetupApi,type RulesRow} from './agentSetup';
import {RulesTargets} from './RulesTargets';
import {teamSetupPrompt} from './teamSetupPrompt';
import {REQUIRED,RULES,agentRules,harnessText,readHarness,writeHarness,type HarnessChoice} from './starterHarness';
import './harness.css';

export const readCliPath=()=>isTauri()?invoke<{localMaintenance:{cliPath:string|null}}>('app_capabilities').then(value=>value.localMaintenance.cliPath,()=>null):Promise.resolve(null);

export function HarnessPicker({value,onChange,cliPath,copy=true,status,children}:{status?:ReactNode;children?:ReactNode;value:HarnessChoice;onChange:(value:HarnessChoice)=>void;cliPath:string|null;copy?:boolean}){
 useLanguage();const text=harnessText(value,cliPath);
 return <div className="harness">
  {status}
  <div className="harness-source" role="radiogroup" aria-label={t('用哪套规范')}>
   {([['BUILTIN','用自带的','和你现有的规范一起用，每条都能关'],['OWN','只用我自己的','只加两条必选的，其他听你的']] as const).map(([id,label,note])=><label key={id}><input type="radio" name="harness-source" checked={value.source===id} onChange={()=>onChange({...value,source:id})}/><span><strong>{t(label)}</strong><small>{t(note)}</small></span></label>)}
  </div>
  <ul className="harness-rules">{RULES.filter(rule=>value.source==='BUILTIN'||REQUIRED.includes(rule.id)).map(rule=>{const locked=REQUIRED.includes(rule.id),on=locked||!value.off.includes(rule.id);return <li key={rule.id}><label>
   <span><strong>{t(rule.title)}</strong><small>{t(rule.note)}</small></span>
   {locked?<Lock size={16} aria-label={t('必选')}/>:<input type="checkbox" role="switch" checked={on} onChange={()=>onChange({...value,off:on?[...value.off,rule.id]:value.off.filter(id=>id!==rule.id)})}/>}
  </label></li>;})}</ul>
  <details className="harness-more" open={value.extra?true:undefined}><summary>{t('加几条自己的')}</summary><textarea aria-label={t('我自己的补充')} value={value.extra} maxLength={4000} rows={3} placeholder={t('例如：所有文档用中文写')} onChange={event=>onChange({...value,extra:event.target.value})}/></details>
  <details className="harness-more"><summary>{t('看全文')}</summary><pre>{text}</pre></details>
  {children}
  {copy&&<CopyAction text={text} label={t('复制规范')} showLabel/>}
 </div>;
}

/** The same rules after setup, under Settings, with where they are in force. */
export function HarnessSettings({readPath=readCliPath,api=hasAgentSetup()?desktopAgentSetup:undefined}:{readPath?:()=>Promise<string|null>;api?:AgentSetupApi}){
 const [value,setValue]=useState(readHarness),[path,setPath]=useState<string|null|undefined>(undefined),[rows,setRows]=useState<RulesRow[]>([]),[busy,setBusy]=useState(false),[error,setError]=useState('');
 const ticket=useRef(0),working=useRef(false);
 useEffect(()=>{let live=true;void readPath().then(next=>{if(live)setPath(next);});return()=>{live=false;};},[readPath]);
 async function look(rules=agentRules(value,path??null)){const id=++ticket.current,[all,found]=await Promise.all([api!.rules(rules),api!.scan().catch(()=>[])]);if(id!==ticket.current)return;const here=new Set([...found.filter(row=>row.installed).map(row=>row.id),...appliedAgents()]);setRows(all.filter(row=>here.has(row.id)));}
 // A changed rule reaches every app that already has the rules, shortly after the last change.
 useEffect(()=>{if(!api||path===undefined)return;const timer=setTimeout(()=>{void (async()=>{try{await syncRules(api,path,value);await look();setError('');}catch{setError(t('暂时读不到各个 Agent 的规范文件，请稍后再试。'));}})();},rows.length?800:0);return()=>clearTimeout(timer);},[api,path,value]);
 async function change(run:()=>Promise<void>){if(working.current)return;working.current=true;setBusy(true);setError('');try{await run();await look();}catch{setError(t('没有完成，请再试一次。'));}finally{working.current=false;setBusy(false);}}
 const write=(ids:string[])=>change(async()=>{const done=await api!.applyRules(ids,agentRules(value,path??null));rememberApplied([...appliedAgents(),...done.filter(rulesWritten).map(row=>row.id)]);});
 const open=rows.filter(row=>row.state!=='UNSUPPORTED'&&row.state!=='EDITED'&&!rulesWritten(row)).map(row=>row.id),active=rows.filter(row=>['EDITED','OUTDATED'].includes(row.state)||rulesWritten(row)),written=active.length>0;
 // The choice alone changes nothing on this computer, so the page opens with what is really in force.
 const status=api&&rows.length>0?<p className="harness-status" role="status" data-active={written}><strong>{written?t('正在生效：{0}',active.map(row=>nameOf(row.id)).join(t('、'))):t('还没有生效')}</strong><small>{written?t('加在它们原有规范的前面，原来的内容照常有效。'):t('你的 Agent 现在只用它们自己原来的规范。点了“写进这些 Agent”，下面这套才会用上。')}</small></p>:null;
 return <HarnessPicker value={value} cliPath={path??null} status={status} onChange={next=>{setValue(next);writeHarness(next);}}>
  {api&&rows.length>0&&<section className="harness-targets"><h3>{t('在哪些 Agent 里生效')}</h3><RulesTargets rows={rows} busy={busy} action={row=>row.state==='EDITED'?<button type="button" disabled={busy} onClick={()=>void write([row.id])}>{t('恢复成这套')}</button>:null}/>
   {(open.length>0||written)&&<div className="harness-actions">{open.length>0&&<button type="button" data-main disabled={busy} onClick={()=>void write(open)}>{t(written?'写进剩下的':'写进这些 Agent')}</button>}{written&&<button type="button" disabled={busy} onClick={()=>void change(async()=>{await api.removeRules();rememberApplied([]);})}>{t('全部撤掉')}</button>}</div>}
   <p>{t('加在你原有规范的前面，原来的内容一个字不改。改了上面的规则，这里会自动更新。')}</p></section>}
  <section className="harness-targets"><h3>{t('搭团队或调整团队')}</h3><p>{t('把这段提示词发给你的主 Agent，它会先问你几个问题，再建好职责、对应的 Skill 和执行对话。')}</p><CopyAction text={teamSetupPrompt(value,path??null)} label={t('复制搭团队的提示词')} showLabel/></section>
  {error&&<p className="first-run-error" role="alert">{error}</p>}
 </HarnessPicker>;
}
