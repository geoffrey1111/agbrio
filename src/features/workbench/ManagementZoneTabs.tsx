import {useEffect,useRef,useState,type ReactNode,type RefObject} from 'react';
import {ChevronLeft,ChevronRight} from 'lucide-react';
import {t} from '../../i18n';

export function ManagementZoneTabs({children,selected,contentKey,containerRef}:{children:ReactNode;selected:string;contentKey:string;containerRef:RefObject<HTMLDivElement|null>}){
 const shell=useRef<HTMLDivElement>(null);
 const [edges,setEdges]=useState({overflow:false,back:false,forward:false});
 const reveal=(target:HTMLElement)=>{
  const el=containerRef.current;if(!el)return;
  const box=el.getBoundingClientRect(),item=target.getBoundingClientRect();
  if(item.left<box.left)el.scrollLeft-=box.left-item.left;
  else if(item.right>box.right)el.scrollLeft+=item.right-box.right;
 };
 useEffect(()=>{
  const el=containerRef.current,outer=shell.current;if(!el||!outer)return;
  const measure=()=>setEdges(previous=>{
   const next={overflow:el.scrollWidth>outer.clientWidth+1,back:el.scrollLeft>1,forward:el.scrollLeft+el.clientWidth<el.scrollWidth-1};
   return Object.keys(next).every(key=>next[key as keyof typeof next]===previous[key as keyof typeof next])?previous:next;
  });
  const wheel=(event:WheelEvent)=>{
   if(event.ctrlKey||event.metaKey||event.deltaX||!event.deltaY||el.scrollWidth<=el.clientWidth)return;
   const before=el.scrollLeft;
   el.scrollLeft+=event.deltaY*(event.deltaMode===1?16:event.deltaMode===2?el.clientWidth:1);
   if(el.scrollLeft!==before)event.preventDefault();
  };
  const resize=()=>{const chosen=el.querySelector<HTMLElement>('[aria-pressed=true]');if(chosen)reveal(chosen);measure();};
  const observer=typeof ResizeObserver==='function'?new ResizeObserver(resize):null;observer?.observe(outer);observer?.observe(el);
  const mutations=new MutationObserver(measure);mutations.observe(el,{childList:true,subtree:true,characterData:true});
  el.addEventListener('scroll',measure,{passive:true});el.addEventListener('wheel',wheel,{passive:false});window.addEventListener('resize',resize);measure();
  return()=>{observer?.disconnect();mutations.disconnect();el.removeEventListener('scroll',measure);el.removeEventListener('wheel',wheel);window.removeEventListener('resize',resize);};
 },[containerRef]);
 useEffect(()=>{const chosen=containerRef.current?.querySelector<HTMLElement>('[aria-pressed=true]');if(chosen)reveal(chosen);},[selected,contentKey]);
 const move=(direction:number)=>{const el=containerRef.current;if(el)el.scrollBy({left:direction*Math.max(160,el.clientWidth*.75),behavior:window.matchMedia?.('(prefers-reduced-motion: reduce)').matches?'auto':'smooth'});};
 return <div ref={shell} className="mz-zones-shell">
  {edges.overflow&&<button type="button" className="mz-zone-scroll" aria-label={t('向左滚动管理区')} disabled={!edges.back} onClick={()=>move(-1)}><ChevronLeft size={18} aria-hidden/></button>}
  <div ref={containerRef} className="mz-zones" role="group" aria-label={t('选择管理区')} onFocusCapture={event=>reveal(event.target as HTMLElement)}>{children}</div>
  {edges.overflow&&<button type="button" className="mz-zone-scroll" aria-label={t('向右滚动管理区')} disabled={!edges.forward} onClick={()=>move(1)}><ChevronRight size={18} aria-hidden/></button>}
 </div>;
}
