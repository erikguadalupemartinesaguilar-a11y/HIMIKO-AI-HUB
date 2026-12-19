'use client'

import { useState } from 'react'
import { api, useApi } from '@/lib/api'
import { Btn, Card, Empty, inputCls, Model, Notice, Page, splitKey, useAction } from './kit'

type Result = { provider: string; model: string; text?: string; latency_ms?: number; error?: number }

export function MultiAi() {
  const { data: models = [] } = useApi<Model[]>('/models')
  const [picked, setPicked] = useState<string[]>([])
  const [message, setMessage] = useState('')
  const [results, setResults] = useState<Result[]>([])
  const act = useAction()
  const toggle = (k: string) => setPicked((p) => (p.includes(k) ? p.filter((x) => x !== k) : p.length < 6 ? [...p, k] : p))

  return (
    <Page title="Multi AI" subtitle="Envía el mismo mensaje a varios modelos a la vez (máximo 6) y compara respuestas y latencia.">
      <Card title="Modelos">
        {models.length === 0 ? <Empty>Escanea modelos en Model Scanner primero.</Empty> : (
          <ul className="grid max-h-56 gap-1 overflow-y-auto md:grid-cols-2">
            {models.map((m) => { const k = `${m.provider}\u0000${m.name}`; return (
              <li key={m.id}><label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={picked.includes(k)} onChange={() => toggle(k)} /><span className="truncate font-mono text-xs">{m.provider}/{m.name}</span></label></li>
            ) })}
          </ul>
        )}
      </Card>
      <form className="flex flex-col gap-3" onSubmit={async (e) => {
        e.preventDefault()
        const r = await act.run(() => api<Result[]>('/multi', { body: { message, targets: picked.map(splitKey) } }))
        if (r) setResults(r)
      }}>
        <textarea required aria-label="Mensaje" rows={3} value={message} onChange={(e) => setMessage(e.target.value)} placeholder="Mensaje para todos los modelos…" className={inputCls} />
        <Btn type="submit" busy={act.busy} disabled={picked.length === 0} className="self-start">Enviar a {picked.length} modelo(s)</Btn>
      </form>
      <Notice error={act.error} />
      <div className="grid gap-3 md:grid-cols-2">
        {results.map((r, i) => (
          <Card key={i} title={`${r.provider}/${r.model}${r.latency_ms ? ` · ${r.latency_ms} ms` : ''}`}>
            {r.error ? <p className="text-sm text-destructive">Falló (HTTP {r.error})</p> : <p className="whitespace-pre-wrap text-sm leading-relaxed">{r.text}</p>}
          </Card>
        ))}
      </div>
    </Page>
  )
}
