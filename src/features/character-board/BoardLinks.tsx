import {useEffect,useState} from 'react';
import {isTauri} from '@tauri-apps/api/core';
import {t,useLanguage} from '../../i18n';
import {publishedBoardApi,type PublishedBoard} from './publishedBoardApi';
import {selectedBoard,selectBoard,subscribeBoardSelection} from './boardSelection';

const SHOWN=6;
const onComputer=()=>isTauri()||Boolean(window.matchMedia?.('(min-width:1101px)')?.matches);
/** Boards by name in the computer's navigation, so one like the production chain is a single click away. */
export function BoardLinks({active,open,api=publishedBoardApi,enabled=onComputer()}:{active:boolean;open:()=>void;api?:Pick<typeof publishedBoardApi,'list'>;enabled?:boolean}){
 useLanguage();const [boards,setBoards]=useState<PublishedBoard[]>([]),[selected,setSelected]=useState(selectedBoard);
 useEffect(()=>subscribeBoardSelection(()=>setSelected(selectedBoard())),[]);
 useEffect(()=>{if(!enabled)return;let live=true;const load=()=>{if(!document.hidden)void api.list().then(rows=>{if(live)setBoards(rows);}).catch(()=>{/* The last list stays; the board page explains a failure. */});};load();const timer=setInterval(load,active?5000:30000);return()=>{live=false;clearInterval(timer);};},[api,enabled,active]);
 if(!boards.length)return null;
 // Must agree with what the board page opens when nothing was picked yet.
 const current=boards.some(row=>row.id===selected)?selected:(boards.find(row=>row.kind==='REVIEW'&&row.replacesLegacy)??(selected==='legacy'||boards.length>1&&!selected?undefined:boards[0]))?.id;
 return <div className="board-links" role="group" aria-label={t('选择看板')}>{boards.slice(0,SHOWN).map(row=><button key={row.id} type="button" aria-pressed={active&&row.id===current} title={row.kind==='CHAIN'?t(row.title):row.title} onClick={()=>{selectBoard(row.id);open();}}>{row.kind==='CHAIN'?t(row.title):row.title}</button>)}</div>;
}
