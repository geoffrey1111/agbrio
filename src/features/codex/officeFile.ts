import {strFromU8,unzipSync} from 'fflate';

export type SheetCell={text:string;colSpan?:number;rowSpan?:number;hidden?:boolean};
export type Sheet={name:string;rows:SheetCell[][];truncated:boolean};
export type DocBlock={kind:'heading'|'paragraph';level?:number;text:string}|{kind:'table';rows:string[][]};
const ROWS=2000,COLUMNS=100,PART_LIMIT=32*1024*1024;

/** Only the XML parts we show are unpacked, and never more than a bounded size. */
function parts(bytes:Uint8Array,wanted:RegExp){
 let total=0;
 const files=unzipSync(bytes,{filter:file=>{if(!wanted.test(file.name))return false;total+=file.originalSize;if(total>PART_LIMIT)throw Error('OFFICE_TOO_LARGE');return true;}});
 return (name:string)=>{const part=files[name];if(!part)return null;const xml=new DOMParser().parseFromString(strFromU8(part),'application/xml');if(xml.getElementsByTagName('parsererror').length)throw Error('OFFICE_INVALID');return xml;};
}
const all=(node:Document|Element,name:string)=>Array.from(node.getElementsByTagNameNS('*',name));
const children=(node:Element,name:string)=>Array.from(node.children).filter(child=>child.localName===name);
const attribute=(node:Element,name:string)=>node.getAttribute(name)??Array.from(node.attributes).find(a=>a.localName===name)?.value??null;

function position(reference:string){const match=/^([A-Z]+)(\d+)$/.exec(reference);if(!match)return null;let column=0;for(const c of match[1])column=column*26+c.charCodeAt(0)-64;return {row:Number(match[2])-1,column:column-1};}
type Format='DATE'|'TIME'|'DATETIME'|'PERCENT'|null;
function formatOf(id:number,custom:Map<number,string>):Format{
 if(id>=14&&id<=17)return 'DATE';if(id>=18&&id<=21||id>=45&&id<=47)return 'TIME';if(id===22)return 'DATETIME';if(id===9||id===10)return 'PERCENT';
 const code=custom.get(id)?.replace(/"[^"]*"|\\.|\[[^\]]*\]/g,'').toLowerCase();if(!code)return null;
 if(code.includes('%'))return 'PERCENT';const date=/[yd]/.test(code),time=/[hs]/.test(code);return date&&time?'DATETIME':date?'DATE':time?'TIME':null;
}
function display(raw:string,format:Format,epoch1904:boolean){
 const value=Number(raw);if(!raw||!Number.isFinite(value))return raw;
 if(format==='PERCENT')return `${Number((value*100).toFixed(2))}%`;
 if(!format)return Number.isInteger(value)?raw:String(Number(value.toPrecision(12)));
 const iso=new Date(Math.round((value+(epoch1904?1462:0)-25569)*86400)*1000).toISOString();
 return format==='DATE'?iso.slice(0,10):format==='TIME'?iso.slice(11,19):`${iso.slice(0,10)} ${iso.slice(11,16)}`;
}
/** Values as last saved by the spreadsheet program. Formulas are never run. */
export function readWorkbook(bytes:Uint8Array):Sheet[]{
 const part=parts(bytes,/^xl\/(?:workbook\.xml|_rels\/workbook\.xml\.rels|sharedStrings\.xml|styles\.xml|worksheets\/[^/]+\.xml)$/);
 const workbook=part('xl/workbook.xml');if(!workbook)throw Error('OFFICE_INVALID');
 const targets=new Map(all(part('xl/_rels/workbook.xml.rels')??workbook,'Relationship').map(r=>[r.getAttribute('Id'),(r.getAttribute('Target')??'').replace(/^\/?(?:xl\/)?/,'xl/')]));
 const plain=(node:Element)=>all(node,'t').filter(t=>t.parentElement?.localName!=='rPh').map(t=>t.textContent??'').join('');
 const strings=all(part('xl/sharedStrings.xml')??new DOMParser().parseFromString('<sst/>','application/xml'),'si').map(plain);
 const styles=part('xl/styles.xml'),custom=new Map(styles?all(styles,'numFmt').map(f=>[Number(f.getAttribute('numFmtId')),f.getAttribute('formatCode')??''] as const):[]);
 const cellXfs=styles?all(styles,'cellXfs')[0]:null,formats=cellXfs?children(cellXfs,'xf').map(x=>formatOf(Number(x.getAttribute('numFmtId')),custom)):[];
 const epoch1904=['1','true'].includes(all(workbook,'workbookPr')[0]?.getAttribute('date1904')??'');
 return all(workbook,'sheet').filter(s=>!['hidden','veryHidden'].includes(s.getAttribute('state')??'')).flatMap(entry=>{
  const xml=part(targets.get(attribute(entry,'id'))??'');if(!xml)return [];
  const rows:SheetCell[][]=[];let truncated=false,width=0;
  all(xml,'row').forEach((row,order)=>{
   const index=Number(row.getAttribute('r')??order+1)-1;if(index>=ROWS){truncated=true;return;}
   const cells:SheetCell[]=[];
   children(row,'c').forEach((cell,i)=>{
    const column=position(cell.getAttribute('r')??'')?.column??i;if(column>=COLUMNS){truncated=true;return;}
    const type=cell.getAttribute('t'),raw=children(cell,'v')[0]?.textContent??'';
    const text=type==='s'?strings[Number(raw)]??'':type==='inlineStr'?plain(cell):type==='b'?(raw==='1'?'TRUE':'FALSE'):type==='str'||type==='e'?raw:display(raw,formats[Number(cell.getAttribute('s')??0)]??null,epoch1904);
    cells[column]={text};if(text)width=Math.max(width,column+1);
   });
   rows[index]=cells;
  });
  while(rows.length&&!rows[rows.length-1]?.some(cell=>cell?.text))rows.pop();
  const grid=Array.from({length:rows.length},(_,r)=>Array.from({length:width},(_,c)=>rows[r]?.[c]??{text:''}));
  for(const merge of all(xml,'mergeCell')){
   const [a,b]=(merge.getAttribute('ref')??'').split(':').map(position);if(!a||!b||!grid[a.row]?.[a.column])continue;
   const lastRow=Math.min(b.row,grid.length-1),lastColumn=Math.min(b.column,width-1);
   for(let r=a.row;r<=lastRow;r++)for(let c=a.column;c<=lastColumn;c++)grid[r][c]={...grid[r][c],hidden:true};
   grid[a.row][a.column]={text:grid[a.row][a.column].text,rowSpan:lastRow-a.row+1,colSpan:lastColumn-a.column+1};
  }
  return [{name:entry.getAttribute('name')??'',rows:grid,truncated}];
 });
}
/** Text, headings and tables of a Word document; layout and pictures stay in the original. */
export function readDocument(bytes:Uint8Array):DocBlock[]{
 const xml=parts(bytes,/^word\/document\.xml$/)('word/document.xml'),body=xml&&all(xml,'body')[0];if(!body)throw Error('OFFICE_INVALID');
 const textOf=(node:Element)=>all(node,'r').flatMap(run=>Array.from(run.children)).map(n=>n.localName==='t'?n.textContent??'':n.localName==='tab'?'\t':n.localName==='br'?'\n':'').join('');
 const blocks:DocBlock[]=[];
 const visit=(parent:Element)=>{for(const node of Array.from(parent.children)){
  if(blocks.length>=5000)return;
  if(node.localName==='p'){const text=textOf(node);if(!text.trim())continue;const style=all(node,'pStyle')[0],level=style&&/^(?:heading|标题)?\s*([1-6])$/i.exec(attribute(style,'val')??'')?.[1];blocks.push(level?{kind:'heading',level:Number(level),text}:{kind:'paragraph',text});}
  else if(node.localName==='tbl')blocks.push({kind:'table',rows:children(node,'tr').map(row=>children(row,'tc').map(cell=>all(cell,'p').map(textOf).join('\n')))});
  else if(node.localName==='sdt'){const content=children(node,'sdtContent')[0];if(content)visit(content);}
 }};
 visit(body);return blocks;
}
