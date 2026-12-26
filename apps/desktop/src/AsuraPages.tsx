import React,{useEffect,useState} from 'react';
import PageEditor,{PageChart} from './PageEditor';
import {invoke} from '@tauri-apps/api/core';

type Row=Record<string,any>;
const call=(operation:string,payload:Row)=>invoke<any>('perform',{action:'asuras',data:{operation,payload}});
const initial=[{type:'paragraph',text:''}];

function Blocks({blocks}:{blocks:Row[]}) {
 return <>{blocks.map((b,i)=>{
  switch(b.type){
   case 'heading':return <h4 key={i}>{b.text}</h4>;
   case 'paragraph':return <p key={i} style={{whiteSpace:'pre-wrap'}}>{b.text}</p>;
   case 'status':return <p key={i}><strong>Status</strong> {b.text}</p>;
   case 'code':return <pre key={i}>{b.text}</pre>;
   case 'checklist':return <ul key={i}>{b.items?.map((x:Row,j:number)=><li key={j}>{x.done?'☑':'☐'} {x.text}</li>)}</ul>;
   case 'table':return <table key={i}><thead><tr>{b.headers?.map((x:string,j:number)=><th key={j}>{x}</th>)}</tr></thead><tbody>{b.rows?.map((r:string[],j:number)=><tr key={j}>{r.map((x,k)=><td key={k}>{x}</td>)}</tr>)}</tbody></table>;
   case 'chart':return <PageChart key={i} points={b.points}/>;
   default:return null;
  }
 })}</>;
}
export default function AsuraPages({agent}:{agent:string}){
 const [pages,setPages]=useState<Row[]>([]),[page,setPage]=useState<Row|null>(null);
 const [title,setTitle]=useState(''),[artifact,setArtifact]=useState(''),[blocks,setBlocks]=useState(JSON.stringify(initial,null,2));
 const [edit,setEdit]=useState(false),[history,setHistory]=useState<Row[]>([]),[comments,setComments]=useState<Row[]>([]);
 const [routines,setRoutines]=useState<Row[]>([]),[routine,setRoutine]=useState('');
 const [comment,setComment]=useState(''),[diff,setDiff]=useState(''),[error,setError]=useState(''),[notice,setNotice]=useState(''),[busy,setBusy]=useState(false);
 const api=(op:string,p:Row={})=>call('page.'+op,{agent_id:agent,...p});
 async function guard(fn:()=>Promise<void>){setBusy(true);setError('');setNotice('');try{await fn()}catch(e){setError(String(e))}finally{setBusy(false)}}
 async function list(){setPages(await api('list'))}
 async function open(id:string){
  const p=await api('get',{id});setPage(p);setTitle(p.title);setBlocks(JSON.stringify(p.blocks,null,2));setEdit(false);setDiff('');
  setHistory(await api('history',{id}));setComments(await api('comments',{id}));setRoutine((await api('routine',{id})).routine_id||'');
 }
 useEffect(()=>{setPage(null);setTitle('');setArtifact('');setEdit(false);setBlocks(JSON.stringify(initial,null,2));if(agent)void guard(async()=>{await list();setRoutines(await call('routine.list',{agent_id:agent}))})},[agent]);
 if(!agent)return <p>Select an active agent to view its Pages.</p>;
 return <section><h3>Local Pages</h3>
  <p>Pages are private to this agent. Create and arrange text, checklists, tables and charts.</p>
  {error&&<p role="alert">{error}</p>}{notice&&<p role="status">{notice}</p>}
  <label>New page title<input value={title} onChange={e=>setTitle(e.target.value)}/></label>
  <label>Optional owned artifact ID<input value={artifact} onChange={e=>setArtifact(e.target.value)}/></label>
  <button disabled={busy||!title.trim()} onClick={()=>{if(confirm('Create a local page?'))void guard(async()=>{const p=await api('create',{title,artifact_id:artifact.trim()||undefined,confirm:true});await list();await open(p.id);setArtifact('')})}}>Create page</button>
  {pages.map(p=><div className="item" key={p.id}><span>{p.title} · revision {p.revision}</span><button onClick={()=>void guard(()=>open(p.id))}>Open</button></div>)}
  {page&&<><h4>{page.title} · revision {page.revision}</h4><Blocks blocks={page.blocks}/>
   {page.source?.artifact_id&&<p>Source artifact {page.source.artifact_id} · {page.source.sha256}</p>}
   <div className="actions"><button onClick={()=>setEdit(!edit)}>{edit?'Cancel edit':'Edit page'}</button>
    <button onClick={()=>void guard(async()=>{const x=await api('export',{id:page.id});await navigator.clipboard.writeText(x.markdown);setNotice('Markdown copied.')})}>Copy Markdown</button>
    <button disabled={busy} onClick={()=>void guard(async()=>{
     const x=await api('export',{id:page.id,revision:page.revision,format:'docx'});
     const bytes=Uint8Array.from(atob(x.base64),(c)=>c.charCodeAt(0));
     const url=URL.createObjectURL(new Blob([bytes],{type:x.mime}));
     const link=document.createElement('a');link.href=url;link.download=x.filename;document.body.appendChild(link);link.click();link.remove();
     setTimeout(()=>URL.revokeObjectURL(url),30000);setNotice('DOCX download requested.');
    })}>Download DOCX</button>
    <button disabled={!artifact.trim()} onClick={()=>{if(confirm('Replace page content from this owned artifact?'))void guard(async()=>{await api('refresh',{id:page.id,expected_revision:page.revision,artifact_id:artifact.trim(),confirm:true});await list();await open(page.id);setNotice('Page refreshed.')})}}>Refresh from artifact ID</button></div>
   {edit&&<><label>Title<input value={title} onChange={e=>setTitle(e.target.value)}/></label>
    <PageEditor blocks={JSON.parse(blocks)} onChange={value=>setBlocks(JSON.stringify(value))}/>
    <p>Types include heading, paragraph, code, checklist, table, chart and status.</p>
    <button disabled={busy} onClick={()=>{if(confirm('Save a new immutable revision?'))void guard(async()=>{await api('revise',{id:page.id,title,blocks:JSON.parse(blocks),expected_revision:page.revision,confirm:true});await list();await open(page.id);setNotice('Revision saved.')})}}>Save revision</button></>}
   <h4>Routine refresh</h4><p>A successful linked routine creates a new Page revision from its report. It keeps the current title and records the artifact checksum.</p>
   <label>Linked routine<select value={routine} onChange={e=>setRoutine(e.target.value)}><option value="">No routine</option>{routines.map(r=><option key={r.id} value={r.id}>{r.name}</option>)}</select></label>
   <button disabled={busy} onClick={()=>{if(confirm('Save the routine link for this Page?'))void guard(async()=>{await api('routine',{id:page.id,expected_revision:page.revision,routine_id:routine||null,confirm:true});setNotice('Routine link saved.')})}}>Save routine link</button>
   <h4>Revisions</h4>{history.map(h=><div className="item" key={h.revision}><span>Revision {h.revision} · {h.created_at}</span><div className="actions">
    <button onClick={()=>void guard(async()=>{const d=await api('compare',{id:page.id,from:h.revision});setDiff(d.diff)})}>Compare with current</button>
    {h.revision!==page.revision&&<button onClick={()=>{if(confirm('Restore as a new revision?'))void guard(async()=>{await api('restore',{id:page.id,revision:h.revision,expected_revision:page.revision,confirm:true});await list();await open(page.id)})}}>Restore</button>}</div></div>)}
   {diff&&<pre>{diff}</pre>}
   <h4>Comments</h4>{comments.map(c=><p key={c.id}>Revision {c.revision} · {c.body}</p>)}
   <label>Comment on current revision<textarea value={comment} onChange={e=>setComment(e.target.value)}/></label>
   <button disabled={!comment.trim()} onClick={()=>{if(confirm('Add comment?'))void guard(async()=>{await api('comment',{id:page.id,revision:page.revision,body:comment,confirm:true});setComments(await api('comments',{id:page.id}));setComment('')})}}>Add comment</button>
  </>}
 </section>;
}
