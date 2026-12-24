import {FloatingMenu} from '../../components/FloatingMenu';
import {useRef,useState,type ReactNode} from 'react';
import {t as uiText,useLanguage} from '../../i18n';
import {copyFileDirectory,copyFileReference,localFileHref} from './localFileReference';
import './localFileLink.css';

/** Local links keep their preview action; path actions use a page-level menu. */
export function LocalFileLink({source,children,open,reveal}:{source:string;children:ReactNode;open:()=>void;reveal?:(source:string)=>Promise<void>}){
 useLanguage();const anchor=useRef<HTMLAnchorElement>(null);
 const[menu,setMenu]=useState(false),[status,setStatus]=useState(''),[failedPath,setFailedPath]=useState('');
 function showMenu(){if(anchor.current)setMenu(true);}
 async function copy(path:string){try{await navigator.clipboard.writeText(path);setStatus(uiText('已复制路径'));setFailedPath('');}catch{setStatus(uiText('复制未成功，可选择文本复制。'));setFailedPath(path);}setMenu(false);anchor.current?.focus();}
 async function showInExplorer(){setMenu(false);try{await reveal?.(source);setStatus('');}catch(e){setStatus(String(e).includes('MEDIA_FILE_UNAVAILABLE')?'找不到':String(e).includes('MEDIA_NONLOCAL_REFERENCE')?'不自动访问网络路径':'无法打开资源管理器');}}
 const folder=copyFileDirectory(source);
 return <span className="r2-local-file-link">
  <a ref={anchor} href={localFileHref(source)} onClick={e=>{e.preventDefault();setMenu(false);open();}} onContextMenu={e=>{e.preventDefault();showMenu();}} onKeyDown={e=>{if(e.key==='ContextMenu'||(e.shiftKey&&e.key==='F10')){e.preventDefault();showMenu();}}}>{children}</a>
  <FloatingMenu open={menu} label={uiText('文件路径')} anchor={()=>anchor.current?.getBoundingClientRect()??null} focusTarget={anchor} onClose={()=>setMenu(false)}>
   {reveal&&<button type="button" role="menuitem" onClick={()=>void showInExplorer()}>在资源管理器中打开</button>}
   <button type="button" role="menuitem" onClick={()=>void copy(copyFileReference(source))}>{uiText('复制文件路径')}</button>
   {folder&&<button type="button" role="menuitem" onClick={()=>void copy(folder)}>{uiText('复制所在目录')}</button>}
  </FloatingMenu>
  {status&&<span className="r2-file-path-status" role="status">{status}{failedPath&&<> <code>{failedPath}</code></>}</span>}
 </span>;
}
