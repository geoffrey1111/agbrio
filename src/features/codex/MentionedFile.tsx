import {useState,type ReactNode} from 'react';
import {t,useLanguage} from '../../i18n';
import {previewProblem} from './filePreviewErrors';
import type {FileInfo} from './messageMedia';

/** A file name written in a message. It is looked up only when someone asks for it, and says so in
 * place when there is nothing to open, instead of raising a failed preview window. */
export function MentionedFile({source,inspect,open,children}:{source:string;inspect:(source:string)=>Promise<FileInfo>;open:()=>void;children:ReactNode}){
 useLanguage();
 const [state,setState]=useState<'IDLE'|'CHECKING'|'MISSING'>('IDLE'),[problem,setProblem]=useState('');
 async function find(){if(state==='CHECKING')return;setState('CHECKING');setProblem('');try{await inspect(source);setState('IDLE');open();}catch(reason){const text=String(reason instanceof Error?reason.message:reason);setProblem(text.includes('MEDIA_FILE_UNAVAILABLE')?t('没找到这个文件，消息里只写了名字'):previewProblem(reason));setState('MISSING');}}
 return <span className="r2-mentioned-file"><code><span role="button" tabIndex={0} aria-busy={state==='CHECKING'||undefined} title={t('查找并打开这个文件')} onClick={()=>void find()} onKeyDown={event=>{if(event.key==='Enter'||event.key===' '){event.preventDefault();void find();}}}>{children}</span></code>{problem&&<small role="status">{problem}</small>}</span>;
}
