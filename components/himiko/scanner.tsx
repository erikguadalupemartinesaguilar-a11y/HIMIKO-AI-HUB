'use client'

import { useState } from 'react'
import { Star } from 'lucide-react'
import { api, refresh, useApi } from '@/lib/api'
import { Btn, Card, Empty, inputCls, Model, Notice, Page, useAction } from './kit'

type Provider = { id: string; name: string; keys: number; key_required: boolean }

export function ModelScanner() {
  const { data: providers = [] } = useApi<Provider[]>('/providers')
  const { data: models = [] } = useApi<Model[]>('/models')
  const scan = useAction()
  const check = useAction()
  const [provider, setProvider] = useState('')
  const [q, setQ] = useState('')
  const [filter, setFilter] = useState<'all' | 'free' | 'fav' | 'ok'>('all')

  const shown = models.filter((m) =>
    m.name.toLowerCase().includes(q.toLowerCase()) &&
    (filter === 'all' || (filter === 'free' && m.is_free) || (filter === 'fav' && m.favorite) || (filter === 'ok' && m.available)),
  )
  const reload = () => Promise.all([refresh('/models'), refresh('/stats')])

  return (
    <Page title="Model Scanner" subtitle="Lee el catálogo oficial de cada proveedor. «Gratis» solo aparece si el proveedor lo informa; si no, es desconocido.">
      <Card>
        <div className="flex flex-wrap items-end gap-3">
          <label className="flex flex-col gap-1 text-xs text-muted-foreground">Proveedor
            <select value={provider} onChange={(e) => setProvider(e.target.value)} className={inputCls}>
              <option value="">Elegir…</option>
              {providers.filter((p) => p.keys > 0 || !p.key_required).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
          </label>
          <Btn busy={scan.busy} disabled={!provider} onClick={async () => { const r = await scan.run(() => api('/models/scan', { body: { provider } })); if (r) { scan.setError(null); reload() } }}>Escanear modelos</Btn>
          <input aria-label="Buscar modelo" placeholder="Buscar…" value={q} onChange={(e) => setQ(e.target.value)} className={`${inputCls} max-w-56`} />
          <select aria-label="Filtro" value={filter} onChange={(e) => setFilter(e.target.value as typeof filter)} className={`${inputCls} max-w-40`}>
            <option value="all">Todos</option><option value="free">Gratuitos</option><option value="fav">Favoritos</option><option value="ok">Verificados</option>
          </select>
        </div>
        <div className="mt-3 flex flex-col gap-2"><Notice error={scan.error} /><Notice error={check.error} /></div>
      </Card>

      {shown.length === 0 ? <Empty>No hay modelos. Añade una clave en API Manager y pulsa «Escanear modelos».</Empty> : (
        <div className="overflow-x-auto rounded-lg border border-border">
          <table className="w-full text-left text-sm">
            <thead className="bg-secondary text-xs text-muted-foreground">
              <tr><th className="p-2">Fav.</th><th className="p-2">Proveedor</th><th className="p-2">Modelo</th><th className="p-2">Precio</th><th className="p-2">Capacidades</th><th className="p-2">Estado</th><th className="p-2"><span className="sr-only">Acciones</span></th></tr>
            </thead>
            <tbody>
              {shown.map((m) => (
                <tr key={m.id} className="border-t border-border">
                  <td className="p-2"><button aria-label={m.favorite ? 'Quitar de favoritos' : 'Marcar favorito'} onClick={async () => { await api('/models/favorite', { body: { id: m.id } }); reload() }}><Star className={`size-4 ${m.favorite ? 'fill-accent text-accent' : 'text-muted-foreground'}`} /></button></td>
                  <td className="p-2">{m.provider}</td>
                  <td className="p-2 font-mono text-xs">{m.name}</td>
                  <td className="p-2">{m.is_free === null ? 'Desconocido' : m.is_free ? 'Gratis' : 'De pago'}</td>
                  <td className="p-2 text-xs text-muted-foreground">{m.capabilities.join(', ') || '—'}</td>
                  <td className="p-2 text-xs">{m.available === null ? 'Sin probar' : m.available ? `Disponible${m.latency_ms ? ` · ${m.latency_ms} ms` : ''}` : 'No disponible'}</td>
                  <td className="p-2 text-right"><Btn variant="ghost" busy={check.busy} onClick={async () => { await check.run(() => api('/models/check', { body: { provider: m.provider, model: m.name } })); reload() }}>Probar</Btn></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Page>
  )
}
