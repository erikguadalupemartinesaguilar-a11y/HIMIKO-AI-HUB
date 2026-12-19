'use client'

import { useState } from 'react'
import { Plus, Trash2 } from 'lucide-react'
import { api, useApi } from '@/lib/api'
import { Btn, Card, inputCls, Model, ModelSelect, Notice, Page, splitKey, useAction } from './kit'

type Agent = { name: string; role: string; model: string }
type Step = { agent: string; role: string; text?: string; latency_ms?: number; error?: number }

const PRESET: Agent[] = [
  { name: 'Planificador', role: 'Divide la tarea en pasos claros', model: '' },
  { name: 'Ejecutor', role: 'Resuelve la tarea siguiendo el plan', model: '' },
  { name: 'Revisor', role: 'Revisa errores y mejora el resultado final', model: '' },
]

export function AiTeam() {
  const { data: models = [] } = useApi<Model[]>('/models')
  const [agents, setAgents] = useState<Agent[]>(PRESET)
  const [task, setTask] = useState('')
  const [steps, setSteps] = useState<Step[]>([])
  const act = useAction()
  const set = (i: number, p: Partial<Agent>) => setAgents((a) => a.map((x, j) => (j === i ? { ...x, ...p } : x)))

  return (
    <Page title="AI Team" subtitle="Equipo secuencial: cada agente recibe la tarea y el trabajo de los anteriores.">
      <Card title="Agentes">
        <ul className="flex flex-col gap-3">
          {agents.map((a, i) => (
            <li key={i} className="grid items-end gap-2 md:grid-cols-[10rem_1fr_16rem_auto]">
              <input aria-label="Nombre" value={a.name} onChange={(e) => set(i, { name: e.target.value })} className={inputCls} />
              <input aria-label="Rol" value={a.role} onChange={(e) => set(i, { role: e.target.value })} className={inputCls} />
              <ModelSelect label="" models={models} value={a.model} onChange={(v) => set(i, { model: v })} />
              <Btn variant="ghost" aria-label="Quitar agente" onClick={() => setAgents(agents.filter((_, j) => j !== i))}><Trash2 className="size-4" /></Btn>
            </li>
          ))}
        </ul>
        {agents.length < 6 && <Btn variant="ghost" className="mt-3" onClick={() => setAgents([...agents, { name: `Agente ${agents.length + 1}`, role: '', model: '' }])}><Plus className="size-4" />Añadir agente</Btn>}
      </Card>
      <form className="flex flex-col gap-3" onSubmit={async (e) => {
        e.preventDefault()
        const r = await act.run(() => api<Step[]>('/team', { body: { task, agents: agents.map((a) => ({ name: a.name, role: a.role, ...splitKey(a.model) })) } }))
        if (r) setSteps(r)
      }}>
        <textarea required aria-label="Tarea" rows={3} value={task} onChange={(e) => setTask(e.target.value)} placeholder="Describe la tarea del equipo…" className={inputCls} />
        <Btn type="submit" busy={act.busy} disabled={agents.length === 0 || agents.some((a) => !a.model)} className="self-start">Ejecutar equipo</Btn>
      </form>
      <Notice error={act.error} />
      {steps.map((s, i) => (
        <Card key={i} title={`${i + 1}. ${s.agent} — ${s.role}${s.latency_ms ? ` · ${s.latency_ms} ms` : ''}`}>
          {s.error ? <p className="text-sm text-destructive">El agente falló (HTTP {s.error}); el equipo se detuvo.</p> : <p className="whitespace-pre-wrap text-sm leading-relaxed">{s.text}</p>}
        </Card>
      ))}
    </Page>
  )
}
