import {useEffect,useLayoutEffect,useRef,useState} from "react";
import {t} from "../../i18n";
import {PanelDivider} from "./PanelDivider";
const KEY="agbrio.list-width.v1",INITIAL=384,MIN=260,MAX=760,READING=420;
const saved=()=>{try{const n=Number(localStorage.getItem(KEY));return n>=MIN&&n<=MAX?n:INITIAL;}catch{return INITIAL;}};
/** Drag line between the conversation list and what is open. The width goes straight to the
 * layout, so dragging never redraws the conversation; a small window borrows from the list
 * and gives it back when there is room again. */
export function ListPaneDivider(){
 const box=useRef<HTMLDivElement>(null),[value,setValue]=useState(saved),[max,setMax]=useState(MAX);
 const shown=Math.min(value,max);
 useLayoutEffect(()=>{box.current?.parentElement?.style.setProperty("--v7-list-width",`${shown}px`);},[shown]);
 useEffect(()=>{const timer=setTimeout(()=>{try{localStorage.setItem(KEY,String(value));}catch{/* Lasts for this window. */}},200);return()=>clearTimeout(timer);},[value]);
 useLayoutEffect(()=>{
  const row=box.current?.parentElement;if(!row||typeof ResizeObserver!=="function")return;
  const measure=()=>{if(row.clientWidth)setMax(Math.max(MIN,Math.min(MAX,row.clientWidth-READING)));};
  const observer=new ResizeObserver(measure);observer.observe(row);measure();return()=>observer.disconnect();
 },[]);
 return <div ref={box} className="v7-list-divider" title={t("拖动调整宽窄，双击还原")}><PanelDivider value={shown} min={MIN} max={max} resetValue={INITIAL} label={t("调整列表宽度")} onChange={next=>setValue(Math.round(next))}/></div>;
}
