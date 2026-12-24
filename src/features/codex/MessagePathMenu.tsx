import {useRef,useState,type MouseEvent,type ReactNode,type Ref} from 'react';
import {FloatingMenu} from '../../components/FloatingMenu';
import type {MediaResolver} from './messageMedia';

/** Prefer the exact code span or selection. Plain paths stop at document
 * punctuation; never guess a parent directory when the resulting path is absent. */
export function contextPath(text:string){
 const trimmed=text.trim().replace(/^`|`$/g,'').replace(/^(?:文件路径[：:]|Path:)\s*/,'');
 if(!trimmed.includes('\n')&&/^[^<>|:*?"`]+[\\/][^<>|:*?"`]+(?:#L\d+|:\d+(?::\d+)?)?$/.test(trimmed)&&!/^https?:/i.test(trimmed))return trimmed.replace(/[。；，,;]+$/,'');
 if(!trimmed.includes('\n')&&/^[^<>|:*?"`]+\.(?:md|txt|csv|json|rs|ts|tsx|js|jsx|py|cs|css|html|yaml|yml|toml|log|xml|sql|pdf|xlsx)(?:#L\d+|:\d+(?::\d+)?)?$/i.test(trimmed))return trimmed;
 if(/^(?:[a-z]:[\\/]|\\\\|\/|\.\.?[\\/])/i.test(trimmed))return trimmed.replace(/[。；，,;]+$/,'');
 const match=/(?:[a-z]:[\\/])[^\n<>`"“”。，；]+/i.exec(text);
 return match?.[0].trim()??null;
}
export function MessagePathMenu({media,children,rootRef}:{media?:MediaResolver;children:ReactNode;rootRef?:Ref<HTMLDivElement>}){
 const[menu,setMenu]=useState<{path:string;x:number;y:number}|null>(null),[error,setError]=useState('');
 const focusTarget=useRef<HTMLElement|null>(null);
 function context(e:MouseEvent<HTMLDivElement>){
  if(!media?.revealPath||(e.target as HTMLElement).closest('a,button,pre,[role="menu"]'))return;
  const target=e.target as HTMLElement;
  const selected=window.getSelection();const selection=selected&&selected.rangeCount&&e.currentTarget.contains(selected.anchorNode)?selected.toString():'';
  const caret=(document as Document&{caretRangeFromPoint?:(x:number,y:number)=>Range|null}).caretRangeFromPoint?.(e.clientX,e.clientY);
  const node=caret?.startContainer;const raw=node&&e.currentTarget.contains(node)&&node.nodeType===Node.TEXT_NODE?node.textContent:null;const offset=caret?.startOffset??0;
  const clickedText=raw?.slice(raw.lastIndexOf('\n',Math.max(0,offset-1))+1,raw.indexOf('\n',offset)<0?undefined:raw.indexOf('\n',offset));
  const path=contextPath(selection||target.closest('code')?.textContent||clickedText||target.textContent||'');
  if(!path)return;e.preventDefault();e.stopPropagation();focusTarget.current=target;setError('');setMenu({path,x:e.clientX,y:e.clientY});
 }
 async function reveal(){const path=menu?.path;setMenu(null);if(!path)return;try{await media?.revealPath?.(path);}catch(e){setError(String(e).includes('MEDIA_FILE_UNAVAILABLE')?'找不到':String(e).includes('MEDIA_NONLOCAL_REFERENCE')?'不自动访问网络路径':'无法打开资源管理器');}}
 return <div className="markdown-message" ref={rootRef} onContextMenu={context}>{children}<FloatingMenu open={Boolean(menu)} label="文件路径" anchor={()=>menu?{left:menu.x,right:menu.x,top:menu.y,bottom:menu.y}:null} focusTarget={focusTarget} onClose={()=>setMenu(null)}><button type="button" role="menuitem" onClick={()=>void reveal()}>在资源管理器中打开</button></FloatingMenu>{error&&<p role="status">{error}</p>}</div>;
}
