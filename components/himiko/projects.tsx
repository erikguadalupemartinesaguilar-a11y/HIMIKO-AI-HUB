'use client'

import { useState } from 'react'
import { GitBranch, GitCommit, Trash2 } from 'lucide-react'
import { api, downloadFile, refresh, uploadBinary, useApi } from '@/lib/api'
import { Btn, Card, Empty, inputCls, Notice, Page, useAction, useProject } from './kit'

type Project = { id: string; name: string; description: string; language: string }
type Git = { initialized: boolean; status?: { path: string; state: string }[]; log?: { id: string; message: string }[]; branches?: string[]; diff?: string }

export function Projects() {
  const { data: projects = [] } = useApi<Project[]>('/projects')
  const { id: current, set } = useProject()
  const act = useAction()
  const [form, setForm] = useState({ name: '', description: '', language: 'rust' })
  const reload = () => Promise.all([refresh('/projects'), refresh('/stats')])

  return (
    <Page title="Projects" subtitle="Cada proyecto es una carpeta aislada: las herramientas nunca salen de ella.">
      <Card title="Nuevo proyecto">
        <form className="grid gap-3 md:grid-cols-4" onSubmit={async (e) => {
          e.preventDefault()
          const p = await act.run(() => api<Project>('/projects', { body: form }), 'Proyecto creado')
          if (p) { set(p.id); setForm({ name: '', description: '', language: 'rust' }); reload() }
        }}>
          <input required aria-label="Nombre" placeholder="Nombre" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} className={inputCls} />
          <input aria-label="Descripción" placeholder="Descripción" value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} className={inputCls} />
          <select aria-label="Lenguaje" value={form.language} onChange={(e) => setForm({ ...form, language: e.target.value })} className={inputCls}>
            {['rust', 'kotlin', 'java', 'typescript', 'javascript', 'python', 'c', 'cpp', 'go', 'html', 'css', 'json', 'markdown'].map((l) => <option key={l}>{l}</option>)}
          </select>
          <Btn type="submit" busy={act.busy}>Crear</Btn>
        </form>
        <div className="mt-3"><Notice error={act.error} ok={act.ok} /></div>
      </Card>

      {projects.length === 0 ? <Empty>No hay proyectos todavía.</Empty> : (
        <ul className="grid gap-3 md:grid-cols-2">
          {projects.map((p) => (
            <li key={p.id} className={`rounded-lg border bg-card p-4 ${current === p.id ? 'border-primary' : 'border-border'}`}>
              <div className="flex items-start gap-2">
                <div className="min-w-0 flex-1"><p className="font-medium">{p.name}</p><p className="truncate text-xs text-muted-foreground">{p.language} · {p.description || 'sin descripción'}</p></div>
                {current === p.id ? <span className="rounded bg-primary px-2 py-0.5 text-xs text-primary-foreground">Activo</span> : <Btn variant="ghost" onClick={() => set(p.id)}>Abrir</Btn>}
              </div>
              <div className="mt-3 flex flex-wrap gap-2">
                <button type="button" className="rounded-md border border-border px-3 py-1.5 text-xs hover:bg-secondary" onClick={() => act.run(() => downloadFile(`/projects/${p.id}/export`, `${p.name}.zip`), 'ZIP exportado')}>Exportar ZIP</button>
                <label className="cursor-pointer rounded-md border border-border px-3 py-1.5 text-xs hover:bg-secondary">Importar ZIP
                  <input type="file" accept=".zip" className="sr-only" onChange={async (e) => {
                    const f = e.target.files?.[0]; if (!f) return
                    await act.run(async () => uploadBinary(`/projects/${p.id}/import`, await f.arrayBuffer()), 'ZIP importado')
                    refresh(`/projects/${p.id}/tree`); e.target.value = ''
                  }} />
                </label>
                <Btn variant="danger" className="ml-auto px-2 py-1.5 text-xs" onClick={async () => {
                  if (!confirm(`¿Eliminar "${p.name}" y todos sus archivos? No se puede deshacer.`)) return
                  await act.run(() => api(`/projects/${p.id}`, { method: 'DELETE' })); if (current === p.id) set(null); reload()
                }}><Trash2 className="size-3.5" />Eliminar</Btn>
              </div>
            </li>
          ))}
        </ul>
      )}
      {current && <GitPanel id={current} />}
    </Page>
  )
}

function GitPanel({ id }: { id: string }) {
  const { data: git } = useApi<Git>(`/projects/${id}/git`)
  const act = useAction()
  const [msg, setMsg] = useState('')
  const [branch, setBranch] = useState('')
  const reload = () => refresh(`/projects/${id}/git`)
  if (!git) return null
  return (
    <Card title="Git local">
      <Notice error={act.error} ok={act.ok} />
      {!git.initialized ? (
        <Btn busy={act.busy} onClick={async () => { await act.run(() => api(`/projects/${id}/git/init`, { method: 'POST', body: {} })); reload() }}>Inicializar repositorio</Btn>
      ) : (
        <div className="flex flex-col gap-4">
          <form className="flex flex-wrap gap-2" onSubmit={async (e) => { e.preventDefault(); const r = await act.run(() => api(`/projects/${id}/git/commit`, { body: { message: msg } }), 'Commit creado'); if (r) { setMsg(''); reload() } }}>
            <input required aria-label="Mensaje del commit" placeholder="Mensaje del commit" value={msg} onChange={(e) => setMsg(e.target.value)} className={`${inputCls} flex-1`} />
            <Btn type="submit" busy={act.busy}><GitCommit className="size-4" />Commit de todo</Btn>
          </form>
          <div className="grid gap-4 md:grid-cols-2">
            <div>
              <h4 className="mb-1 text-xs text-muted-foreground">Cambios ({git.status?.length ?? 0})</h4>
              <ul className="max-h-40 overflow-y-auto font-mono text-xs">{git.status?.map((s) => <li key={s.path}>{s.state} {s.path}</li>)}</ul>
              <h4 className="mb-1 mt-3 text-xs text-muted-foreground">Ramas</h4>
              <ul className="flex flex-wrap gap-2 text-xs">{git.branches?.map((b) => <li key={b}><button className="flex items-center gap-1 rounded border border-border px-2 py-1 hover:bg-secondary" onClick={async () => { await act.run(() => api(`/projects/${id}/git/checkout`, { body: { name: b } })); reload() }}><GitBranch className="size-3" />{b}</button></li>)}</ul>
              <form className="mt-2 flex gap-2" onSubmit={async (e) => { e.preventDefault(); const r = await act.run(() => api(`/projects/${id}/git/branch`, { body: { name: branch } }), 'Rama creada'); if (r) { setBranch(''); reload() } }}>
                <input required aria-label="Nueva rama" placeholder="nueva-rama" value={branch} onChange={(e) => setBranch(e.target.value)} className={inputCls} /><Btn type="submit" variant="ghost">Crear</Btn>
              </form>
            </div>
            <div>
              <h4 className="mb-1 text-xs text-muted-foreground">Historial</h4>
              <ul className="max-h-48 overflow-y-auto text-xs">{git.log?.map((l) => <li key={l.id} className="truncate"><code className="text-muted-foreground">{l.id.slice(0, 7)}</code> {l.message}</li>)}</ul>
            </div>
          </div>
          {git.diff && <pre className="max-h-64 overflow-auto rounded-md bg-background p-3 text-xs">{git.diff}</pre>}
        </div>
      )}
    </Card>
  )
}
