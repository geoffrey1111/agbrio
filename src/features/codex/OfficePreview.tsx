import {createElement,useMemo,useState} from 'react';
import {t} from '../../i18n';
import {readDocument,readWorkbook} from './officeFile';

/** Loaded only when someone opens a spreadsheet or Word file. */
export default function OfficePreview({bytes,kind}:{bytes:Uint8Array;kind:'sheet'|'document'}){
 const [active,setActive]=useState(0);
 const content=useMemo(()=>{try{return kind==='sheet'?{sheets:readWorkbook(bytes)}:{blocks:readDocument(bytes)};}catch{return null;}},[bytes,kind]);
 if(!content)return <p role="alert">{t('这个文件的内容读不出来，可能加了密码或已损坏。请下载后查看。')}</p>;
 if(content.blocks)return <div className="agbrio-file-doc"><p className="agbrio-file-note">{t('只显示文字和表格，图片和版式请看原文件。')}</p>{content.blocks.map((block,i)=>block.kind==='table'?<table className="agbrio-file-csv" key={i}><tbody>{block.rows.map((row,r)=><tr key={r}>{row.map((cell,c)=><td key={c}>{cell}</td>)}</tr>)}</tbody></table>:createElement(block.kind==='heading'?`h${Math.min(6,(block.level??1)+1)}`:'p',{key:i},block.text))}</div>;
 const sheet=content.sheets[active];
 if(!sheet)return <p>{t('这个表格里没有可显示的内容。')}</p>;
 return <>{content.sheets.length>1&&<div className="agbrio-file-tabs" role="group" aria-label={t('工作表')}>{content.sheets.map((s,i)=><button type="button" key={i} aria-pressed={i===active} onClick={()=>setActive(i)}>{s.name}</button>)}</div>}
  {sheet.truncated&&<p className="agbrio-file-note">{t('表格较大，只显示前 2000 行、100 列。')}</p>}
  {sheet.rows.length?<table className="agbrio-file-csv"><tbody>{sheet.rows.map((row,r)=><tr key={r}>{row.map((cell,c)=>cell.hidden?null:<td key={c} colSpan={cell.colSpan} rowSpan={cell.rowSpan}>{cell.text}</td>)}</tr>)}</tbody></table>:<p>{t('这个表格里没有可显示的内容。')}</p>}</>;
}
