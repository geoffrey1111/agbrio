import {AgentMark} from './AgentLogo';
import {useState,type ReactNode} from 'react';
import {ExternalLink,RefreshCw,SquareTerminal} from 'lucide-react';
import {t,useLanguage} from '../../i18n';
import {AgentOffers} from '../onboarding/AgentPicker';
import {AddOwnAgent,OwnAgentDetails} from '../onboarding/AddOwnAgent';
import {NODE,isOwn,nameOf,useFoundAgents,type AgentSetupApi,type FoundAgent} from '../onboarding/agentSetup';
import {AgentMore} from './AgentPage';
import {CopyAction} from './NativeReaderActions';
import {connectPrompt,useStarlingAccess,type EntryApi} from './starlingAccess';
import {SettingsFold,type SettingsTone} from './SettingsIndex';

/** An app Starling has settings of its own for. The others only need the shared connection. */
export type AgentPanel={id:string;anchor:string;status?:string;tone?:SettingsTone;attention?:boolean;panel:ReactNode};

/** The catalog is long, so it opens with the first few. */
const FIRST=9;

/** Every AI app in one list: the ones that take work and the ones that can be added. */
export function AgentDirectory({active,panels,setup,access,children}:{active:boolean;panels:AgentPanel[];setup?:AgentSetupApi;access?:EntryApi;children?:ReactNode}){
 useLanguage();
 const [whole,setWhole]=useState(false);
 const {found,failed,accept,rescan}=useFoundAgents(setup,active),{endpoint}=useStarlingAccess(access,active&&Boolean(setup));
 const apps=(found??[]).filter(row=>row.id!==NODE),of=(id:string)=>apps.find(row=>row.id===id);
 const others=apps.filter(row=>(row.installed||isOwn(row))&&!panels.some(item=>item.id===row.id)),missing=apps.filter(row=>!row.installed&&!isOwn(row)&&!panels.some(item=>item.id===row.id));
 const version=(row?:FoundAgent)=>row?.installed&&row.version?row.version:undefined;
 const app=(row:FoundAgent)=><div className="agent-actions"><button type="button" onClick={()=>void setup!.open(row.id,false).catch(()=>{})}><SquareTerminal size={16} aria-hidden/>{t(row.signedIn===false?'去登录':'打开 {0}',nameOf(row.id))}</button><button type="button" onClick={()=>void setup!.open(row.id,true).catch(()=>{})}><ExternalLink size={16} aria-hidden/>{t('官网')}</button></div>;
 return <div className="agent-directory">
  {panels.length+others.length>0&&<section aria-labelledby="agents-work"><header><div><h3 id="agents-work">{t(setup?'能派活的 Agent':'Agent 连接')}</h3>{setup&&<p>{t('Starling 可以把任务交给它们，也能收到它们的结果。')}</p>}</div>{setup&&<button type="button" className="agent-rescan" onClick={()=>void rescan()}><RefreshCw size={15} aria-hidden/>{t('重新查找')}</button>}</header>
   <div className="settings-folds">{panels.map(item=>{const row=of(item.id),absent=row?.installed===false&&item.tone!=='ok',signedOut=row?.installed&&row.signedIn===false;
    return <SettingsFold key={item.id} id={item.anchor} icon={<AgentMark id={item.id}/>} label={nameOf(item.id)} detail={version(row)} status={absent?t(row?.windowOnly?'差命令行版':'未安装'):signedOut?t('还没登录'):item.status??(row?.installed?t('已安装'):undefined)} tone={absent?(row?.windowOnly?'need':'muted'):signedOut?'need':item.tone??(row?.installed?'ok':'muted')} attention={item.attention}>
     {absent&&setup&&<div className="agent-offers"><AgentOffers api={setup} found={apps.length?found!:[]} rows={[row!]} onFound={accept}/></div>}
     {absent&&setup?<AgentMore>{item.panel}</AgentMore>:item.panel}{row?.installed&&setup&&app(row)}
    </SettingsFold>;})}
    {others.map(row=><SettingsFold key={row.id} icon={<AgentMark id={row.id}/>} label={nameOf(row.id)} detail={version(row)} status={t(!row.installed?'找不到程序':row.signedIn===false?'还没登录':'可以派活')} tone={!row.installed||row.signedIn===false?'need':'ok'}>
     <p>{t('新建对话时选 {0}，或让管理对话派给它。第一次用之前，先在它自己的应用里登录。',nameOf(row.id))}</p>
     {endpoint&&<details className="agent-more-connect"><summary>{t('让它也能操作 Starling')}</summary><p>{t('把连接提示词发给 {0}，它会自己连上 Starling。',nameOf(row.id))}</p><div className="agent-copy"><CopyAction text={connectPrompt(endpoint)} label={t('复制连接提示词')} showLabel/></div></details>}
     {isOwn(row)?<OwnAgentDetails api={setup!} row={row} onFound={accept}/>:app(row)}
    </SettingsFold>)}</div></section>}
  {setup&&!found&&<p className="agent-looking" role="status">{t(failed?'暂时读不到这台电脑上的 Agent，请点“重新查找”。':'正在查找这台电脑上的 Agent…')}</p>}
  {children&&<section aria-labelledby="agents-shared"><header><div><h3 id="agents-shared">{t('大家共用')}</h3></div></header><div className="settings-folds">{children}</div></section>}
  {setup&&found&&<section aria-labelledby="agents-add"><header><div><h3 id="agents-add">{t('可以添加')}</h3>{missing.length>0&&<p>{t('从官方来源下载，装好后会出现在上面。')}</p>}</div></header>
   {missing.length>0&&<div className="agent-offers" data-grid><AgentOffers api={setup!} found={found!} rows={whole?missing:missing.slice(0,FIRST)} onFound={accept}/></div>}
   {missing.length>FIRST&&<button type="button" className="agent-whole" aria-expanded={whole} onClick={()=>setWhole(value=>!value)}>{whole?t('收起'):t('再看 {0} 个',missing.length-FIRST)}</button>}
   <AddOwnAgent api={setup} onFound={accept}/></section>}
 </div>;
}
