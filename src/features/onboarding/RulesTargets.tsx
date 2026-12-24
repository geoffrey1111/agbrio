import {Check,LoaderCircle,TriangleAlert} from 'lucide-react';
import {t} from '../../i18n';
import {nameOf,rulesWritten,type RulesRow} from './agentSetup';

export const rulesNote=(row:RulesRow):string=>{switch(row.state){
 case 'CURRENT':return row.skills==='EDITED'?t('已生效。有同名 Skill 是你自己的，没有覆盖'):t('已生效');
 case 'OUTDATED':return t('还是旧版');
 case 'EDITED':return t('里面的内容被改过');
 case 'MISSING':return t('还没写入');
 case 'UNSUPPORTED':return t('它没有固定的规范文件，需要你贴给它');
 case 'RULES_MARKERS_DAMAGED':return t('标记被改坏了，请打开文件看一下');
 case 'RULES_FILE_ENCODING_UNSUPPORTED':return t('文件不是 UTF-8 编码，没有改动它');
 case 'RULES_FILE_CHANGED':return t('文件刚好有别的改动，再试一次');
 default:return t('没有写进去，再试一次');
}};
/** Where the rules live, one line per app. */
export function RulesTargets({rows,busy,action}:{rows:RulesRow[];busy?:boolean;action?:(row:RulesRow)=>React.ReactNode}){
 return <ul className="rules-targets">{rows.map(row=><li key={row.id} data-state={rulesWritten(row)?'DONE':row.state==='MISSING'||row.state==='UNSUPPORTED'?'TODO':'WARN'}>{busy&&row.state!=='UNSUPPORTED'?<LoaderCircle size={16} className="v4-progress-spinner" aria-hidden/>:rulesWritten(row)?<Check size={16} aria-hidden/>:row.state==='MISSING'||row.state==='UNSUPPORTED'?<i aria-hidden/>:<TriangleAlert size={16} aria-hidden/>}<span><strong>{nameOf(row.id)}</strong><small title={row.path??undefined}>{rulesNote(row)}</small></span>{action?.(row)}</li>)}</ul>;
}
