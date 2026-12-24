import * as Dialog from '@radix-ui/react-dialog';
import {useCallback,useEffect,useLayoutEffect,useRef,useState,type ReactNode} from 'react';
import './floatingMenu.css';

type Bounds={left:number;right:number;top:number;bottom:number};
type Props={open:boolean;label:string;anchor:()=>Bounds|null;onClose:()=>void;focusTarget?:{current:HTMLElement|null};align?:'start'|'end';startAtEnd?:boolean;children:ReactNode};
/** The same Portal/focus layer as the application's dialogs, outside message
 * paint/overflow contexts. Only the menu owns its buttons and surface styles. */
export function FloatingMenu({open,label,anchor,onClose,focusTarget,align='start',startAtEnd=false,children}:Props){
 const content=useRef<HTMLDivElement>(null),[element,setElement]=useState<HTMLDivElement|null>(null),[position,setPosition]=useState({left:8,top:8});
 const mount=useCallback((node:HTMLDivElement|null)=>{content.current=node;setElement(node);},[]);
 useLayoutEffect(()=>{if(!open)return;const box=anchor(),menu=content.current?.getBoundingClientRect();if(!box||!menu)return;
  const width=window.innerWidth,height=window.innerHeight;
  const left=Math.max(8,Math.min(align==='end'?box.right-menu.width:box.left,width-menu.width-8));
  const below=box.bottom+6,top=Math.max(8,Math.min(below+menu.height>height-8?box.top-menu.height-6:below,height-menu.height-8));
  setPosition(old=>old.left===left&&old.top===top?old:{left,top});
 },[open,element,anchor,align]);
 useEffect(()=>{if(!open)return;const closeOnScroll=(event:Event)=>{if(!(event.target instanceof Node)||!content.current?.contains(event.target))onClose();};
  const outside=(event:PointerEvent)=>{if(event.target instanceof Node&&!content.current?.contains(event.target)&&!focusTarget?.current?.contains(event.target))onClose();};
  document.addEventListener('pointerdown',outside,true);
  window.addEventListener('scroll',closeOnScroll,true);window.addEventListener('resize',onClose);
  return()=>{document.removeEventListener('pointerdown',outside,true);window.removeEventListener('scroll',closeOnScroll,true);window.removeEventListener('resize',onClose);};
 },[open,onClose,focusTarget]);
 function items(){return Array.from(content.current?.querySelectorAll<HTMLElement>('[role="menuitem"]:not(:disabled)')??[]);}
 return <Dialog.Root open={open} onOpenChange={next=>{if(!next)onClose();}} modal={false}><Dialog.Portal>
  <Dialog.Content ref={mount} role="menu" aria-label={label} aria-labelledby={undefined} aria-describedby={undefined} className="r2-floating-menu" style={position}
   onOpenAutoFocus={event=>{event.preventDefault();const options=items();(startAtEnd?options.at(-1):options[0])?.focus({preventScroll:true});}}
   onCloseAutoFocus={event=>event.preventDefault()}
   onEscapeKeyDown={event=>{event.preventDefault();event.stopPropagation();onClose();focusTarget?.current?.focus({preventScroll:true});}}
   onKeyDown={event=>{if(event.key==='Tab'){onClose();return;}if(!['ArrowDown','ArrowUp','Home','End'].includes(event.key))return;
    event.preventDefault();event.stopPropagation();const options=items();if(!options.length)return;const index=options.indexOf(document.activeElement as HTMLElement);
    const next=event.key==='Home'?0:event.key==='End'?options.length-1:index<0?(event.key==='ArrowUp'?options.length-1:0):(index+options.length+(event.key==='ArrowDown'?1:-1))%options.length;options[next]?.focus();}}>
   <Dialog.Title className="r2-floating-menu-title" aria-hidden="true">{label}</Dialog.Title>{children}
  </Dialog.Content>
 </Dialog.Portal></Dialog.Root>;
}
