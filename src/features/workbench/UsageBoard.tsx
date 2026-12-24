import {ExternalLink} from 'lucide-react';
import {t,useLanguage} from '../../i18n';
import {NODE,isOwn,nameOf,useFoundAgents,type AgentSetupApi} from '../onboarding/agentSetup';
import {AgentMark} from './AgentLogo';
import {CodexQuota,type CodexQuotaApi,type QuotaProvider} from './CodexQuota';

/** One entry per platform whose limits can be read. A new platform needs a reader and one line here. */
export type UsageSource={id:string;provider:QuotaProvider;api:CodexQuotaApi};
export function UsageBoard({sources,active,setup}:{sources:UsageSource[];active:boolean;setup?:AgentSetupApi}){
 useLanguage();
 const {found}=useFoundAgents(setup,active),others=(found??[]).filter(row=>row.installed&&row.id!==NODE&&!sources.some(item=>item.id===row.id));
 // Without a look at the computer (on the phone, or before it ends) every readable platform stays.
 const shown=sources.filter(item=>found?.find(row=>row.id===item.id)?.installed!==false);
 return <div className="usage-page">
  {!shown.length&&!others.length&&<p className="r2-settings-empty">{t('还没有 Agent。到“连接”里添加一个，它的额度会出现在这里。')}</p>}
  <div className="usage-board">{shown.map(item=><CodexQuota key={item.id} provider={item.provider} api={item.api} active={active} mark={<AgentMark id={item.id}/>}/>)}</div>
  {others.length>0&&<section className="settings-card usage-others" aria-labelledby="usage-others"><h3 id="usage-others">{t('额度要在它们自己的应用里看')}</h3><ul>{others.map(row=><li key={row.id}><AgentMark id={row.id}/><span><strong>{nameOf(row.id)}</strong><small>{t(row.id==='PI'?'按你所选模型的服务商计费，没有统一额度。':'Starling 还读不到它的额度。')}</small></span>{!isOwn(row)&&<button type="button" onClick={()=>void setup!.open(row.id,false).catch(()=>{})}><ExternalLink size={15} aria-hidden/>{t('打开 {0}',nameOf(row.id))}</button>}</li>)}</ul></section>}
 </div>;
}
