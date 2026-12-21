import React,{useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';

type Row=Record<string,any>;
const api=(operation:string,payload:Row)=>invoke<any>('perform',{action:'asuras',data:{operation,payload}});
export default function AsuraTemplates({agent,onImport}:{agent:string;onImport:(id:string)=>Promise<void>}){
 const [license,setLicense]=useState(''),[author,setAuthor]=useState(''),[skills,setSkills]=useState<Row[]>([]),[chosen,setChosen]=useState<string[]>([]);
 const [requests,setRequests]=useState('');
 const [pkg,setPkg]=useState<Row|null>(null),[preview,setPreview]=useState<Row|null>(null),[error,setError]=useState(''),[notice,setNotice]=useState('');
 async function guard(fn:()=>Promise<void>){setError('');setNotice('');try{await fn()}catch(e){setError(String(e))}}
 useEffect(()=>{setChosen([]);setSkills([]);if(agent)void guard(async()=>setSkills((await api('skill.list',{agent_id:agent})).filter((s:Row)=>s.status==='approved')))},[agent]);
 return <section><h3>Portable agent templates</h3>
  <p>Templates contain profile text and selected approved skills. They exclude memory, conversations, credentials, resources and routines. Imported skills require review. Checksums verify integrity, not authorship.</p>
  {error&&<p role="alert">{error}</p>}{notice&&<p role="status">{notice}</p>}
  {agent&&<><label>License<input value={license} onChange={e=>setLicense(e.target.value)} placeholder="e.g. MIT"/></label>
   <label>Author<input value={author} onChange={e=>setAuthor(e.target.value)}/></label>
   <label>Requested tool names, separated by commas<input value={requests} onChange={e=>setRequests(e.target.value)}/></label>
   {skills.map(s=><label className="check" key={s.id}><input type="checkbox" checked={chosen.includes(s.id)} onChange={e=>setChosen(old=>e.target.checked?[...old,s.id]:old.filter(x=>x!==s.id))}/>{s.name} v{s.revision}</label>)}
   <button disabled={!license.trim()||!author.trim()} onClick={()=>{if(confirm('Export the profile and selected skills after reviewing their content?'))void guard(async()=>{
    const p=await api('template.export',{agent_id:agent,license,author,skill_ids:chosen,permission_requests:requests.split(',').map(x=>x.trim()).filter(Boolean),confirm:true});
    setPkg(p);setPreview(await api('template.preview',p));setNotice('Review the package before saving.');
   })}}>Prepare export</button></>}
  <label>Review template file<input type="file" accept=".json,application/json" onChange={e=>{const f=e.target.files?.[0];setPkg(null);setPreview(null);if(f)void guard(async()=>{
   if(f.size>65536)throw new Error('Template exceeds 64 KB');const p=JSON.parse(await f.text());const v=await api('template.preview',p);setPkg(p);setPreview(v);
  })}}/></label>
  {pkg&&preview&&<><pre>{JSON.stringify({preview,manifest:pkg.manifest,sha256:pkg.sha256},null,2)}</pre>
   <button onClick={()=>{const url=URL.createObjectURL(new Blob([JSON.stringify(pkg,null,2)],{type:'application/json'}));const a=document.createElement('a');a.href=url;a.download='vijaya-agent-template.json';a.click();URL.revokeObjectURL(url)}}>Save package</button>
   <button onClick={()=>{if(confirm('Import as a new agent with no resource grants?'))void guard(async()=>{const r=await api('template.import',{...pkg,confirm:true});setPkg(null);setPreview(null);await onImport(r.id);setNotice('Agent imported. Skills remain drafts.')})}}>Import new agent</button>
   <button onClick={()=>{setPkg(null);setPreview(null)}}>Dismiss</button></>}
 </section>;
}
