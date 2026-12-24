import {useCallback,useEffect,useRef,useState} from 'react';
import {Check,Copy,LoaderCircle,RefreshCw} from 'lucide-react';
import {t} from '../../i18n';
import {ConversationAvatar} from '../workbench/ConversationHome';
import {claudeFolderLink,claudeSessionLink,openClaudeLink} from '../workbench/claudeNewSession';
import {agentName,agentOf,type SetupAgent} from './firstRunModel';
import type {FirstRunApi} from './firstRunApi';
import {buildTeam,readManagerCreation,readTeamDirectory,writeManagerCreation,type TeamDirectory,type TeamRow} from './setupTeam';
import type {HarnessChoice} from './starterHarness';
import {teamSetupOpening,teamSetupPrompt} from './teamSetupPrompt';
import type {TeamNode} from './SetupTeamMap';
import {nameOf} from './agentSetup';
import {threadAvatarKind} from '../workbench/watchPresentation';

export type SetupTeam=ReturnType<typeof useSetupTeam>;
/** TALK: the owner's own AI app asks the questions and builds the team. PICK: join conversations that exist. */
export function useSetupTeam({api,agents,managerAgent,active,watching,harness,cliPath,skillReady,setError}:{api:FirstRunApi;agents:SetupAgent[];managerAgent:SetupAgent|null;active:boolean;/** Stays on after this step, until the setup is closed. */watching:boolean;harness:HarnessChoice;cliPath:string|null;skillReady:boolean;setError:(text:string)=>void}){
 const [mode,setMode]=useState<'TALK'|'PICK'>('TALK'),[directory,setDirectory]=useState<TeamDirectory|null>(null),[revision,setRevision]=useState(0);
 const [name,setName]=useState(()=>t('我的团队')),[manager,setManager]=useState(''),[members,setMembers]=useState<string[]>([]);
 const [folder,setFolder]=useState(''),[projects,setProjects]=useState<string[]>([]),[creation,setCreation]=useState<string|null>(readManagerCreation),[talking,setTalking]=useState(false),[paste,setPaste]=useState(false);
 const [built,setBuilt]=useState<{name:string;manager:TeamNode;members:TeamNode[]}|null>(null);
 const requests=useRef(new Map<string,string>()),known=useRef<Set<string>|null>(null),own=useRef(false);
 const rows=directory?.rows??[],picked=rows.find(row=>row.id===manager),viaClaude=managerAgent==='CLAUDE_CODE',talk=mode==='TALK';
 const accept=useCallback((next:TeamDirectory)=>{setDirectory(next);setManager(old=>next.rows.some(row=>row.id===old&&row.agent===managerAgent)?old:'');setMembers(old=>old.filter(id=>next.rows.some(row=>row.id===id)));},[managerAgent]);
 const key=agents.join();
 useEffect(()=>{if(!active)return;let live=true;setDirectory(null);void readTeamDirectory(api,agents).then(next=>{if(live)accept(next);}).catch(()=>{if(live)setDirectory({rows:[],zones:[]});});return()=>{live=false;};},[active,api,key,revision,accept]);
 useEffect(()=>{if(!active||!api.creation)return;let live=true;void api.creation.options().then(value=>{if(live){setProjects(value.projects);setFolder(old=>old||value.projects[0]||'');}}).catch(()=>{});return()=>{live=false;};},[active,api]);
 // The team is built over there, step by step. A new area is the only proof that it exists, so that is
 // what is watched, and it keeps filling in while the owner goes on with the setup.
 useEffect(()=>{if(!watching||!api.management)return;let live=true,reading=false;const look=()=>{if(reading||document.hidden||own.current)return;reading=true;void api.management!.read().then(({zones})=>{if(!live||own.current)return;
   if(!known.current){known.current=new Set(zones.map(zone=>zone.id));return;}
   const zone=zones.find(item=>!known.current!.has(item.id)&&item.managerId),lead=zone?.managerId?agentOf(zone.managerId):null;if(!zone||!lead)return;
   const now={name:zone.name,manager:{id:zone.managerId!,label:zone.manager?.label??zone.name,agent:lead},members:zone.members.flatMap(row=>{const agent=agentOf(row.threadId);return agent?[{id:row.threadId,label:row.conversation?.label??nameOf(agent),agent}]:[];})};
   setBuilt(old=>JSON.stringify(old)===JSON.stringify(now)?old:now);
  }).catch(()=>{}).finally(()=>{reading=false;});};look();const timer=setInterval(look,4000);return()=>{live=false;clearInterval(timer);};},[watching,api]);

 const node=(row:TeamRow):TeamNode=>({id:row.id,label:row.label,agent:row.agent});
 const app=managerAgent?agentName[managerAgent]:'';
 const action=talk?(creation?'检查创建结果':talking?'继续':viaClaude?'去 Claude Code 里聊':'新建对话开始聊'):'建好团队';
 const disabled=talk?!talking&&!viaClaude&&!creation&&(!folder.trim()||!api.creation):directory===null||!manager||!name.trim();
 const prompt=teamSetupPrompt(harness,cliPath);
 async function settleCreation(id:string,receipt:{status:string;result?:{watch?:{threadId:string}}|null}){
  if(receipt.status==='COMPLETE'&&receipt.result?.watch?.threadId){writeManagerCreation(null);setCreation(null);setTalking(true);return;}
  if(receipt.status==='REJECTED'){writeManagerCreation(null);setCreation(null);setError(t('没有建成，也没有发出任何内容。请检查文件夹后再试。'));return;}
  setCreation(id);setError(t('还在创建，稍后再点一次检查。不会重复创建。'));
 }
 async function openClaude(){
  const link=skillReady?claudeSessionLink(folder,teamSetupOpening()):{url:claudeFolderLink(folder),prefilled:false};
  // Without the skill the whole prompt has to travel, and it is too long for a link.
  if(!link.prefilled){await (api.copyText?.(prompt)??navigator.clipboard.writeText(prompt));}
  setPaste(!link.prefilled);
  (api.openLink??openClaudeLink)(link.url);setTalking(true);
 }
 /** True when this screen has nothing left to do. */
 async function run(review:boolean):Promise<boolean>{
  if(talk){
   if(!api.creation&&!viaClaude||!managerAgent)throw Error('SETUP_READ_UNAVAILABLE');
   if(creation){await settleCreation(creation,await api.creation!.receipt(creation));return false;}
   if(talking)return true;
   if(viaClaude){await openClaude();return false;}
   const id=crypto.randomUUID();writeManagerCreation(id);setCreation(id);
   try{await settleCreation(id,await api.creation!.create({requestId:id,provider:managerAgent,directory:folder.trim(),model:null,effort:null,text:prompt}));}
   catch(reason){
    if(String(reason).includes('NOT_STARTED')){writeManagerCreation(null);setCreation(null);setError(t('没有建成，也没有发出任何内容。请检查文件夹后再试。'));return false;}
    setError(t('还不能确认有没有建成。请点“检查创建结果”，不会重复创建。'));
   }
   return false;
  }
  const lead=picked;if(!lead)return false;
  own.current=true;
  await buildTeam(api,{name:name.trim(),managerId:lead.id,memberIds:members},requests.current,review);
  setBuilt({name:name.trim(),manager:node(lead),members:rows.filter(row=>members.includes(row.id)).map(node)});return true;
 }
 return {mode,setMode,app,prompt,talking,paste,openClaude,directory,rows,name,setName,manager,setManager:(id:string)=>{setManager(id);setMembers(old=>old.filter(item=>item!==id));},members,setMembers,folder,setFolder,projects,viaClaude,creation,built,action,disabled,run,refresh:()=>setRevision(value=>value+1),
  preview:{manager:!talk&&picked?node(picked):null,members:talk?[]:rows.filter(row=>members.includes(row.id)).map(node)}};
}

const FIRST=5;
function Rows({rows,type,name,checked,onToggle}:{rows:TeamRow[];type:'radio'|'checkbox';name:string;checked:(id:string)=>boolean;onToggle:(id:string)=>void}){
 const [all,setAll]=useState(false),shown=all?rows:rows.filter((row,index)=>index<FIRST||checked(row.id));
 return <>{shown.map(row=><label key={row.id} className="team-row"><input type={type} name={name} checked={checked(row.id)} onChange={()=>onToggle(row.id)}/><ConversationAvatar id={row.id} kind={threadAvatarKind(row.id)}/><span><strong>{row.label}</strong><small>{[nameOf(row.agent),row.folder].filter(Boolean).join(' · ')}</small></span><Check size={17} className="team-check" aria-hidden/></label>)}
  {shown.length<rows.length&&<button type="button" className="first-run-text" onClick={()=>setAll(true)}>{t('显示全部 {0} 条',rows.length)}</button>}</>;
}
const TOPICS=['平时让 Agent 做什么','有没有现成的规范和 Skill','哪个平台做哪类事','经验记在哪','什么时候来找你'];
export function TeamStep({team,managerAgent,busy,onCopy}:{team:SetupTeam;managerAgent:SetupAgent;busy:boolean;onCopy:(text:string)=>Promise<boolean>}){
 const [copied,setCopied]=useState(false);
 const leads=team.rows.filter(row=>row.agent===managerAgent),others=team.rows.filter(row=>row.id!==team.manager);
 if(team.mode==='TALK')return <div className="team-step team-talk" aria-busy={busy}>
  <section className="team-topics"><h2 id="team-topics">{t('它会问你这五件事')}</h2><ol aria-labelledby="team-topics">{TOPICS.map(topic=><li key={topic}>{t(topic)}</li>)}</ol></section>
  <p className="team-after">{t('问完给你一份方案。你同意后，它自己建好职责、对应的 Skill 和执行对话。')}</p>
  {!team.talking&&<label className="team-name">{t(team.viaClaude?'在哪个文件夹工作（可以不填）':'在哪个文件夹工作')}<input list="setup-projects" value={team.folder} disabled={Boolean(team.creation)} placeholder={t('选择或输入电脑上的文件夹')} onChange={event=>team.setFolder(event.target.value)}/><datalist id="setup-projects">{team.projects.map(path=><option key={path} value={path}/>)}</datalist></label>}
  {team.talking&&<p role="status" className="first-run-waiting"><LoaderCircle size={15} className="v4-progress-spinner" aria-hidden/>{t(team.viaClaude?team.paste?'提示词已复制。到 {0} 的新对话里粘贴，再按回车。搭好后这里会自动出现团队。':'到 {0} 里按回车开始聊。搭好后这里会自动出现团队。':'对话已经在 {0} 里开始了。搭好后这里会自动出现团队。',team.app)}</p>}
  <div className="team-other"><button type="button" className="first-run-text" onClick={()=>void onCopy(team.prompt).then(setCopied)}>{copied?<Check size={15} aria-hidden/>:<Copy size={15} aria-hidden/>}{t(copied?'已复制，粘贴到任意对话':'复制完整提示词')}</button>
   {team.talking&&team.viaClaude&&<button type="button" className="first-run-text" onClick={()=>void team.openClaude().catch(()=>{})}>{t('再打开一次 Claude')}</button>}
   {leads.length>0&&!team.talking&&!team.creation&&<button type="button" className="first-run-text" onClick={()=>team.setMode('PICK')}>{t('不聊，自己选对话')}</button>}</div>
 </div>;
 return <div className="team-step" aria-busy={busy}>
  <label className="team-name">{t('团队名字')}<input value={team.name} maxLength={60} onChange={event=>team.setName(event.target.value)}/></label>
  <fieldset><legend>{t('管理对话')}<button type="button" className="team-refresh" aria-label={t('刷新列表')} title={t('刷新列表')} disabled={busy} onClick={team.refresh}><RefreshCw size={15}/></button></legend>
   <Rows rows={leads} type="radio" name="setup-manager" checked={id=>team.manager===id} onToggle={team.setManager}/></fieldset>
  {team.manager&&others.length>0&&<fieldset><legend>{t('执行对话')}<small>{t('可以先不选，以后管理对话会自己建')}</small></legend><Rows rows={others} type="checkbox" name="setup-member" checked={id=>team.members.includes(id)} onToggle={id=>team.setMembers(old=>old.includes(id)?old.filter(item=>item!==id):[...old,id])}/></fieldset>}
  <button type="button" className="first-run-text" disabled={busy} onClick={()=>team.setMode('TALK')}>{t('还是让它问我')}</button>
 </div>;
}
