import React from 'react';
type Block=Record<string,any>;
const types=['heading','paragraph','code','checklist','table','chart','status'];
const fresh=(type:string):Block=>type==='checklist'?{type,items:[]}:
 type==='table'?{type,headers:['Column'],rows:[]}:type==='chart'?{type,points:[]}:{type,text:''};

export default function PageEditor({blocks,onChange}:{blocks:Block[],onChange:(blocks:Block[])=>void}){
 const update=(i:number,b:Block)=>onChange(blocks.map((x,j)=>j===i?b:x));
 const move=(i:number,delta:number)=>{const copy=[...blocks];[copy[i],copy[i+delta]]=[copy[i+delta],copy[i]];onChange(copy)};
 return <div>{blocks.map((b,i)=><fieldset key={i}><legend>Block {i+1} · {b.type}</legend>
  {'text' in b&&<label>Text<textarea value={b.text} maxLength={16000} rows={b.type==='heading'?2:5} onChange={e=>update(i,{...b,text:e.target.value})}/></label>}
  {b.type==='checklist'&&<>{b.items.map((item:Block,j:number)=><div key={j}>
   <label><input type="checkbox" checked={item.done} onChange={e=>update(i,{...b,items:b.items.map((x:Block,k:number)=>j===k?{...x,done:e.target.checked}:x)})}/> Completed item {j+1}</label>
   <label>Item text<input value={item.text} onChange={e=>update(i,{...b,items:b.items.map((x:Block,k:number)=>j===k?{...x,text:e.target.value}:x)})}/></label>
   <button onClick={()=>update(i,{...b,items:b.items.filter((_:Block,k:number)=>j!==k)})}>Remove item {j+1}</button>
  </div>)}<button disabled={b.items.length>=100} onClick={()=>update(i,{...b,items:[...b.items,{text:'',done:false}]})}>Add checklist item</button></>}
  {b.type==='table'&&<><div style={{overflowX:'auto'}}><table><thead><tr>{b.headers.map((h:string,j:number)=><th key={j}>
   <input aria-label={'Column '+(j+1)+' heading'} value={h} onChange={e=>update(i,{...b,headers:b.headers.map((x:string,k:number)=>j===k?e.target.value:x)})}/>
   <button disabled={b.headers.length===1} onClick={()=>update(i,{...b,headers:b.headers.filter((_:string,k:number)=>j!==k),rows:b.rows.map((r:string[])=>r.filter((_,k)=>j!==k))})}>Remove column {j+1}</button>
  </th>)}</tr></thead><tbody>{b.rows.map((r:string[],j:number)=><tr key={j}>{r.map((cell,k)=><td key={k}><input aria-label={'Row '+(j+1)+' column '+(k+1)} value={cell} onChange={e=>update(i,{...b,rows:b.rows.map((x:string[],n:number)=>n===j?x.map((v,m)=>m===k?e.target.value:v):x)})}/></td>)}<td><button onClick={()=>update(i,{...b,rows:b.rows.filter((_:string[],k:number)=>j!==k)})}>Remove row {j+1}</button></td></tr>)}</tbody></table></div>
   <button disabled={b.headers.length>=20} onClick={()=>update(i,{...b,headers:[...b.headers,'Column'],rows:b.rows.map((r:string[])=>[...r,''])})}>Add column</button>
   <button disabled={b.rows.length>=200} onClick={()=>update(i,{...b,rows:[...b.rows,b.headers.map(()=>'')]})}>Add row</button></>}
  {b.type==='chart'&&<>{b.points.map((p:Block,j:number)=><div key={j}>
   <label>Label<input value={p.label} onChange={e=>update(i,{...b,points:b.points.map((x:Block,k:number)=>j===k?{...x,label:e.target.value}:x)})}/></label>
   <label>Value<input type="number" step="any" value={p.value} onChange={e=>{const value=e.target.valueAsNumber;if(Number.isFinite(value))update(i,{...b,points:b.points.map((x:Block,k:number)=>j===k?{...x,value}:x)})}}/></label>
   <button disabled={b.points.length===1} onClick={()=>update(i,{...b,points:b.points.filter((_:Block,k:number)=>j!==k)})}>Remove point {j+1}</button>
  </div>)}<button disabled={b.points.length>=100} onClick={()=>update(i,{...b,points:[...b.points,{label:'',value:0}]})}>Add chart point</button></>}
  <div className="actions"><button disabled={i===0} onClick={()=>move(i,-1)}>Move up</button><button disabled={i===blocks.length-1} onClick={()=>move(i,1)}>Move down</button><button disabled={blocks.length===1} onClick={()=>onChange(blocks.filter((_,j)=>i!==j))}>Remove block</button></div>
 </fieldset>)}
 <label>Add block<select value="" disabled={blocks.length>=100} onChange={e=>{const b=fresh(e.target.value);if(b.type==='chart')b.points=[{label:'',value:0}];onChange([...blocks,b])}}><option value="" disabled>Choose a block type</option>{types.map(t=><option key={t} value={t}>{t}</option>)}</select></label>
 </div>
}

export function PageChart({points}:{points:{label:string,value:number}[]}){
 const scale=Math.max(...points.map(p=>Math.abs(p.value)),1);
 return <figure aria-label="Bar chart"><svg role="img" aria-label="Values relative to zero. Exact values appear below." viewBox={'0 0 600 '+(points.length*30+10)} style={{width:'100%',maxHeight:500}}>
 <line x1={300} x2={300} y1={0} y2={points.length*30+10} stroke="currentColor"/>
 {points.map((p,i)=>{const width=Math.abs(p.value)/scale*280;return <g key={i}><title>{p.label+' '+p.value}</title><rect x={p.value<0?300-width:300} y={i*30+5} width={width} height={20} fill="currentColor"/></g>})}
 </svg><figcaption><ul>{points.map((p,i)=><li key={i}>{p.label} · {p.value}</li>)}</ul></figcaption></figure>
}
