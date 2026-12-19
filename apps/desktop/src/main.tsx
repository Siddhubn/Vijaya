import React, {useEffect, useState} from 'react';
import {createRoot} from 'react-dom/client';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import './style.css';

type Model={id:string;name:string;size_bytes:number;status:string;metadata:{architecture:string}};
type Conversation={id:string;title:string;updated_at:string};
type Message={role:string;content:string};
type Hardware={os:string;architecture:string;cpu:{model:string;threads:number};memory:{total_bytes:number;available_bytes:number};gpus:{model:string;vendor:string}[];storage:{free_bytes:number;total_bytes:number;filesystem:string};tier:string};
type Dashboard={hardware:Hardware;models:Model[];conversations:Conversation[];active:string|null;root:string;runtime:{state:string}};
type Settings={rag:{embedding_model_id:string|null;chunk_chars:number;overlap_chars:number};network:{model_catalog_enabled:boolean;model_downloads_enabled:boolean;updates_enabled:boolean};inference:{default_context_tokens:number;temperature:number;top_p:number};[key:string]:unknown};
type Catalog={repository:string;filename:string;size_bytes:number;sha256:string;url:string};
const call=<T,>(action:string,data:unknown={})=>invoke<T>('perform',{action,data});
const gb=(n:number)=>(n/1024**3).toFixed(1)+' GB';
const pages=['Overview','Chat','Models','Hardware','Knowledge','Conversations','Diagnostics','Settings'] as const;
type Page=typeof pages[number];
const icons:Record<Page,string>={Overview:'◫',Chat:'◌',Models:'▤',Hardware:'▧',Knowledge:'▥',Conversations:'≡',Diagnostics:'⌁',Settings:'⚙'};
function App(){
 const [page,setPage]=useState<Page>('Overview'),[dash,setDash]=useState<Dashboard|null>(null);
 const [busy,setBusy]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState('');
 const [path,setPath]=useState(''),[prompt,setPrompt]=useState(''),[model,setModel]=useState(''),[cid,setCid]=useState<string|null>(null);
 const [image,setImage]=useState('');
 const [messages,setMessages]=useState<Message[]>([]),[knowledge,setKnowledge]=useState(false);
 const [settings,setSettings]=useState<Settings|null>(null),[doctor,setDoctor]=useState<unknown>(null);
 const [catalog,setCatalog]=useState<Catalog[]>([]),[query,setQuery]=useState(''),[sources,setSources]=useState<unknown[]>([]);
 async function refresh(){const d=await call<Dashboard>('dashboard');setDash(d);setModel(v=>v||d.active||d.models[0]?.id||'');}
 async function task(fn:()=>Promise<void>){setBusy(true);setError('');setNotice('');try{await fn()}catch(e){setError(String(e))}finally{setBusy(false)}}
 useEffect(()=>{void task(refresh)},[]);
 useEffect(()=>{let disposed=false;let off:(()=>void)|undefined;
   void listen<{id:string;token:string}>('chat-token',e=>setMessages(old=>{
     const next=[...old];const last=next[next.length-1];
     if(last?.role==='assistant')next[next.length-1]={...last,content:last.content+e.payload.token};
     else next.push({role:'assistant',content:e.payload.token});
     return next;
   })).then(f=>{if(disposed)f();else off=f});return ()=>{disposed=true;off?.()};
 },[]);
 function navigate(p:Page){setPage(p);setError('');setNotice('');setPath('');if(p==='Settings')void task(async()=>setSettings(await call<Settings>('settings')));if(p==='Diagnostics')void task(async()=>setDoctor(await call('doctor')));}
 async function openConversation(id:string){await task(async()=>{const r=await call<{messages:Message[];conversation:Conversation}>('conversation',{id});setCid(id);setMessages(r.messages);setPage('Chat')})}
 async function send(){if(!prompt.trim()||!model)return;const text=prompt;const attachment=image;setImage('');setPrompt('');setMessages(m=>[...m,{role:'user',content:text}]);await task(async()=>{const r=await call<{id:string;content:string}>('chat',{model,prompt:text,conversation_id:cid,knowledge,image:attachment||undefined});setCid(r.id);setMessages(m=>m.at(-1)?.role==='assistant'?m:[...m,{role:'assistant',content:r.content}]);await refresh()})}
 const h=dash?.hardware;
 return <div className="shell">
  <aside><div className="brand"><div className="mark">V</div><div><strong>Vijaya</strong><small>PORTABLE LOCAL AI</small></div></div>
   <div className="navlabel">WORKSPACE</div>
   <nav>{pages.map(p=><button key={p} className={page===p?'selected':''} onClick={()=>navigate(p)}><span className="icon">{icons[p]}</span>{p}</button>)}</nav>
   <div className="sidefoot"><span className="dot"/> Local workspace <small>Vijaya 0.1</small></div>
  </aside>
  <main><header><div><div className="eyebrow">VIJAYA / WORKSPACE</div><h1>{page}</h1></div><span className="pill"><span className="dot"/> Local only</span></header>
   {error&&<div role="alert" className="alert">{error}</div>}{notice&&<div role="status" className="notice">{notice}</div>}
   {busy&&<div role="status" className="loading">Working…</div>}
   {page==='Overview'&&<><section className="hero"><div className="eyebrow">YOUR PORTABLE AI WORKSPACE</div><h2>Intelligence, wherever you go.</h2><p>Run local models from your portable drive. Vijaya adapts to the hardware available on this computer.</p><div className="actions"><button className="primary" onClick={()=>navigate('Chat')}>Open chat →</button><button onClick={()=>navigate('Models')}>Manage models</button></div></section>
    <div className="grid"><section><div className="eyebrow">HOST MEMORY</div><h3>{h?gb(h.memory.total_bytes):'—'}</h3><p>{h?gb(h.memory.available_bytes)+' available':'Scanning host'}</p></section><section><div className="eyebrow">PORTABLE STORAGE</div><h3>{h?gb(h.storage.free_bytes):'—'}</h3><p>Free space</p></section><section><div className="eyebrow">MODEL LIBRARY</div><h3>{dash?.models.length??0}</h3><p>Installed models</p></section></div>
    <section><h3>Recent conversations</h3>{dash?.conversations.length?dash.conversations.slice(0,5).map(c=><button className="row" key={c.id} onClick={()=>void openConversation(c.id)}>{c.title}<span>→</span></button>):<p>No conversations yet. Start a chat after importing a model.</p>}</section></>}
   {page==='Models'&&<><section><h3>Import a GGUF model</h3><p>Enter the full path to a local GGUF file. Vijaya verifies and copies it to the portable library.</p><div className="inline"><input aria-label="GGUF file path" placeholder="/path/to/model.gguf" value={path} onChange={e=>setPath(e.target.value)}/><button className="primary" disabled={busy||!path} onClick={()=>void task(async()=>{await call('import',{path});setPath('');await refresh();setNotice('Model imported and verified.')})}>Import</button></div></section>
    <section><h3>Installed models</h3>{!dash?.models.length&&<p>No models installed.</p>}{dash?.models.map(m=><div className="item" key={m.id}><div><strong>{m.name}</strong><small>{gb(m.size_bytes)} · {m.metadata.architecture} · {dash.active===m.id?'Active':'Installed'}</small></div><div className="actions"><button disabled={busy} onClick={()=>void task(async()=>{await call('activate',{id:m.id});await refresh()})}>Activate</button><button className="danger" disabled={busy} onClick={()=>{if(confirm('Permanently remove '+m.name+'?'))void task(async()=>{await call('remove',{id:m.id,confirmed:true});await refresh()})}}>Remove</button></div></div>)}</section>
    <section><h3>Official catalog</h3><p>Enable online catalog and downloads in Settings before browsing.</p><button disabled={busy} onClick={()=>void task(async()=>setCatalog(await call<Catalog[]>('catalog')))}>Browse catalog</button>{catalog.map(f=><div className="item" key={f.url}><div><strong>{f.filename}</strong><small>{f.repository} · {gb(f.size_bytes)}</small></div><button disabled={busy} onClick={()=>{if(confirm('Download '+f.filename+'?'))void task(async()=>{await call('download',f);await refresh()})}}>Download</button></div>)}</section></>}
   {page==='Hardware'&&<section><h3>Host capability profile</h3><p>Detected on this computer. Backend availability depends on the installed runtime.</p><div className="details">{[['Operating system',h?.os+' / '+h?.architecture],['CPU',h?.cpu.model],['Threads',h?.cpu.threads],['Memory',h&&gb(h.memory.total_bytes)],['Available memory',h&&gb(h.memory.available_bytes)],['GPUs',h?.gpus.map(g=>g.vendor+' '+g.model).join(', ')||'None detected'],['Capability tier',h?.tier],['Filesystem',h?.storage.filesystem],['Portable root',dash?.root]].map(([k,v])=><div key={String(k)}><span>{k}</span><strong>{v}</strong></div>)}</div></section>}
   {page==='Chat'&&<section className="chat"><div className="item"><label>Model <select value={model} onChange={e=>setModel(e.target.value)}><option value="">Select a model</option>{dash?.models.map(m=><option key={m.id} value={m.id}>{m.name}</option>)}</select></label><button onClick={()=>{setCid(null);setMessages([])}} disabled={busy}>New chat</button></div>
    <div className="messages">{!messages.length&&<p>Choose a model and ask a question to begin.</p>}{messages.map((m,i)=><div className={'message '+m.role} key={i}><div className="eyebrow">{m.role}</div><div>{m.content}</div></div>)}</div>
    <label>Attach PNG or JPEG for a configured vision model <input type="file" accept="image/png,image/jpeg" onChange={e=>{const f=e.target.files?.[0];if(!f)return;if(f.size>4_000_000){setError('Image exceeds 4 MB');return}const reader=new FileReader();reader.onload=()=>setImage(String(reader.result));reader.readAsDataURL(f)}}/></label>
    {image&&<button onClick={()=>setImage('')}>Remove attachment</button>}
    <label className="check"><input type="checkbox" checked={knowledge} onChange={e=>setKnowledge(e.target.checked)}/> Include local knowledge</label>
    <textarea aria-label="Message" placeholder="Ask Vijaya…" value={prompt} onChange={e=>setPrompt(e.target.value)} onKeyDown={e=>{if(e.key==='Enter'&&!e.shiftKey){e.preventDefault();if(!busy)void send()}}}/>
    <div className="actions"><button className="primary" disabled={busy||!model||!prompt.trim()} onClick={()=>void send()}>Send message</button><button onClick={()=>void task(async()=>{await call('stop');setNotice('Runtime stopped.')})}>Stop runtime</button></div></section>}
   {page==='Conversations'&&<section><h3>Saved conversations</h3>{!dash?.conversations.length&&<p>No saved conversations.</p>}{dash?.conversations.map(c=><div className="item" key={c.id}><button className="row" onClick={()=>void openConversation(c.id)}>{c.title}</button><button className="danger" onClick={()=>{if(confirm('Permanently delete this conversation?'))void task(async()=>{await call('delete_conversation',{id:c.id,confirmed:true});await refresh()})}}>Delete</button></div>)}</section>}
   {page==='Knowledge'&&<><section><h3>Add a local document</h3><p>Supports text, Markdown, source code and PDF with pdftotext installed.</p><div className="inline"><input placeholder="Document path" value={path} onChange={e=>setPath(e.target.value)}/><button className="primary" disabled={busy||!path} onClick={()=>void task(async()=>{await call('knowledge_add',{path});setPath('');setNotice('Document indexed locally.')})}>Index</button></div></section><section><h3>Search knowledge</h3><button disabled={busy} onClick={()=>void task(async()=>{await call('knowledge_reindex');setNotice('Embedding index updated.')})}>Reindex embeddings</button><div className="inline"><input placeholder="Search terms" value={query} onChange={e=>setQuery(e.target.value)}/><button disabled={busy||!query} onClick={()=>void task(async()=>setSources(await call<unknown[]>('knowledge_search',{query})))}>Search</button></div><pre>{sources.length?JSON.stringify(sources,null,2):''}</pre></section></>}
   {page==='Diagnostics'&&<section><h3>System health</h3><button onClick={()=>void task(async()=>setDoctor(await call('doctor')))}>Run checks</button><pre>{JSON.stringify(doctor,null,2)}</pre></section>}
   {page==='Settings'&&settings&&<section><h3>Preferences</h3><p>Network access is disabled by default. Enabling the catalog permits requests to official model repositories.</p>
    {(['model_catalog_enabled','model_downloads_enabled','updates_enabled'] as const).map(k=><label className="check" key={k}><input type="checkbox" checked={settings.network[k]} onChange={e=>setSettings({...settings,network:{...settings.network,[k]:e.target.checked}})}/>{k.replaceAll('_',' ')}</label>)}
    <label>Local embedding model <select value={settings.rag?.embedding_model_id||''} onChange={e=>setSettings({...settings,rag:{...settings.rag,embedding_model_id:e.target.value||null}})}><option value="">Keyword search</option>{dash?.models.map(m=><option key={m.id} value={m.id}>{m.name}</option>)}</select></label>
    <p>Choose a compatible embedding GGUF, then reindex existing documents in Knowledge.</p>
    <label>Document chunk size in characters<input type="number" min="256" max="16384" value={settings.rag.chunk_chars} onChange={e=>setSettings({...settings,rag:{...settings.rag,chunk_chars:Number(e.target.value)}})}/></label>
    <label>Chunk overlap in characters<input type="number" min="0" value={settings.rag.overlap_chars} onChange={e=>setSettings({...settings,rag:{...settings.rag,overlap_chars:Number(e.target.value)}})}/></label>
    <label>Default context tokens<input type="number" value={settings.inference.default_context_tokens} onChange={e=>setSettings({...settings,inference:{...settings.inference,default_context_tokens:Number(e.target.value)}})}/></label>
    <button className="primary" onClick={()=>void task(async()=>{await call('save_settings',settings);setNotice('Settings saved.')})}>Save settings</button>
    <h3>Portable updates</h3><p>Enable updates and save settings to check the official Vijaya releases. Staged changes apply on the next portable launcher start.</p>
    <div className="actions"><button disabled={busy} onClick={()=>void task(async()=>{const r=await call<unknown>('update_check');setNotice(r?'Available release: '+JSON.stringify(r):'You are up to date.')})}>Check</button>
    <button disabled={busy} onClick={()=>{if(confirm('Download and stage the latest official release?'))void task(async()=>{await call('update_stage');setNotice('Restart using Vijaya launcher to apply the update.')})}}>Stage update</button>
    <button disabled={busy} onClick={()=>{if(confirm('Restore the previous portable release on next launch?'))void task(async()=>{await call('update_rollback');setNotice('Rollback queued for the next launcher start.')})}}>Roll back</button></div></section>}
  </main>
 </div>
}
createRoot(document.getElementById('root')!).render(<App/>);
