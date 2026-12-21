import React,{useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';

type Row=Record<string,any>;
const vault=(action:string,payload:Row={})=>invoke<Row>('vault_action',{action,payload});
const api=(operation:string,payload:Row={})=>invoke<Row>('perform',{action:'asuras',data:{operation,payload}});
export default function AsuraConnections(){
 const [state,setState]=useState<Row>({}),[labels,setLabels]=useState<string[]>([]),[repos,setRepos]=useState<string[]>([]);
 const [pass,setPass]=useState(''),[label,setLabel]=useState('github'),[secret,setSecret]=useState('');
 const [repo,setRepo]=useState(''),[page,setPage]=useState(1),[issues,setIssues]=useState<Row|null>(null);
 const [online,setOnline]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState(''),[busy,setBusy]=useState(false);
 async function refresh(){
  const s=await vault('status');setState(s);
  setLabels(s.unlocked?(await vault('list')).labels:[]);
  setRepos((await api('github.status')).repositories);
  setOnline(!!(await api('status')).network);
 }
 async function guard(fn:()=>Promise<void>){setBusy(true);setError('');setNotice('');try{await fn()}catch(e){setError(String(e))}finally{setBusy(false)}}
 useEffect(()=>{void guard(refresh)},[]);
 function unlock(){const p=pass;setPass('');void guard(async()=>{await vault(state.exists?'unlock':'create',{passphrase:p,confirm:true});await refresh()})}
 return <section><h3>Vault and connections</h3>
  <p>The portable vault encrypts credentials with your passphrase. Keep the passphrase safe. Full backups include the encrypted vault. Connections are disabled on restore.</p>
  {error&&<p role="alert">{error}</p>}{notice&&<p role="status">{notice}</p>}
  {!state.unlocked?<><label>Vault passphrase<input type="password" autoComplete={state.exists?'current-password':'new-password'} value={pass} onChange={e=>setPass(e.target.value)}/></label>
   <button disabled={busy||pass.length<12} onClick={unlock}>{state.exists?'Unlock vault':'Create vault'}</button></>:<>
   <button onClick={()=>void guard(async()=>{await vault('lock');setSecret('');setPass('');setIssues(null);await refresh()})}>Lock vault</button>
   <label>Credential label<input value={label} onChange={e=>setLabel(e.target.value)}/></label>
   <label>Credential<input type="password" autoComplete="off" value={secret} onChange={e=>setSecret(e.target.value)}/></label>
   <button disabled={busy||!label||!secret} onClick={()=>{if(confirm('Save this credential in the encrypted vault? Replacing github revokes its repository grants.')){const value=secret;setSecret('');void guard(async()=>{await vault('put',{label,secret:value,confirm:true});await refresh();setNotice('Credential saved.')})}}}>Save credential</button>
   {labels.map(l=><div className="item" key={l}><span>{l}</span><button onClick={()=>{if(confirm('Delete this credential?'))void guard(async()=>{await vault('delete',{label:l,confirm:true});await refresh()})}}>Delete</button></div>)}
  </>}
  <h4>GitHub issues</h4><p>Use a fine-grained token limited to the intended repositories with Issues read access. Save it under the label github. Requests go to api.github.com.</p>
  <label className="check"><input type="checkbox" checked={online} onChange={e=>{const enabled=e.target.checked;if(confirm('Change online Asuras access?'))void guard(async()=>{await api('network',{enabled,confirm:true});await refresh()})}}/> Enable online Asuras tools</label>
  <label>Repository owner/name<input value={repo} onChange={e=>setRepo(e.target.value)}/></label>
  <button disabled={busy||!state.unlocked||!labels.includes('github')||!repo.trim()} onClick={()=>{if(confirm('Allow read-only issue access to '+repo+'?'))void guard(async()=>{await api('github.authorize',{repository:repo.trim(),confirm:true});await refresh()})}}>Authorize repository</button>
  {repos.map(r=><div className="item" key={r}><span>{r}</span><div className="actions">
   <button disabled={!online||!state.unlocked||busy} onClick={()=>{if(confirm('Read open issues from '+r+'?'))void guard(async()=>{setIssues(await api('github.issues',{repository:r,page,confirm:true}))})}}>Read issues</button>
   <button onClick={()=>{if(confirm('Revoke access to '+r+'?'))void guard(async()=>{await api('github.revoke',{repository:r,confirm:true});setIssues(null);await refresh()})}}>Revoke</button>
  </div></div>)}
  <label>Issue page<input type="number" min={1} max={10} value={page} onChange={e=>setPage(Number(e.target.value))}/></label>
  {issues&&<><p>Untrusted content from {issues.repository}</p>{issues.issues.map((i:Row)=><article key={i.number}><h5>#{i.number} · {i.title}</h5><pre>{i.body}</pre></article>)}</>}
 </section>;
}
