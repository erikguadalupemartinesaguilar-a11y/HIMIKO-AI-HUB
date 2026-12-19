'use client'

import { useState } from 'react'
import { api, useApi } from '@/lib/api'
import { Btn, Card, Empty, inputCls, Notice, Page, useAction } from './kit'

type Ranked = { provider: string; model: string; is_free: boolean | null; latency_ms: number | null }

export function AutoAi() {
  const [mode, setMode] = useState('auto')
  const [paid, setPaid] = useState(false)
  const act = useAction()
  const [list, setList] = useState<Ranked[] | null>(null)
  useApi('/stats')
  return (
    <Page title="Auto AI" subtitle="Ordena tus modelos disponibles según el modo. Solo se consideran proveedores con clave activa; FREE ONLY excluye cualquier modelo cuyo precio sea desconocido.">
      <Card>
        <div className="flex flex-wrap items-end gap-3">
          <label className="flex flex-col gap-1 text-xs text-muted-foreground">Modo
            <select value={mode} onChange={(e) => setMode(e.target.value)} className={inputCls}>
              <option value="auto">Auto</option><option value="free">FREE ONLY</option><option value="fast">Más rápido</option><option value="quality">Mejor calidad</option><option value="coding">Programación</option><option value="reasoning">Razonamiento</option>
            </select>
          </label>
          <label className="flex items-center gap-2 pb-2 text-sm"><input type="checkbox" checked={paid} onChange={(e) => setPaid(e.target.checked)} />Permitir modelos de pago</label>
          <Btn busy={act.busy} onClick={async () => setList((await act.run(() => api('/auto/rank', { body: { mode, allow_paid: paid } }))) ?? null)}>Calcular orden</Btn>
        </div>
        <div className="mt-3"><Notice error={act.error} /></div>
      </Card>
      {list && (list.length === 0 ? <Empty>No hay modelos que cumplan el modo. Escanea modelos y valida una clave primero.</Empty> : (
        <Card title="Orden de preferencia (el primero se usa; los demás son respaldo ante errores)">
          <ol className="flex flex-col gap-1 text-sm">
            {list.map((r, i) => (
              <li key={`${r.provider}${r.model}`} className="flex gap-3 rounded-md border border-border px-3 py-2">
                <span className="text-muted-foreground">{i + 1}.</span><span className="font-mono text-xs">{r.provider}/{r.model}</span>
                <span className="ml-auto text-xs text-muted-foreground">{r.is_free === null ? 'precio desconocido' : r.is_free ? 'gratis' : 'de pago'}{r.latency_ms ? ` · ${r.latency_ms} ms` : ''}</span>
              </li>
            ))}
          </ol>
          <p className="mt-3 text-xs text-muted-foreground">Para usarlo, elige «AUTO AI» en AI Chat con este mismo modo.</p>
        </Card>
      ))}
    </Page>
  )
}
