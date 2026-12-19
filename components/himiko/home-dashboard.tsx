'use client'

import { useApi } from '@/lib/api'
import { SCREENS } from './screens'

const STATS: [string, string][] = [
  ['providers_connected', 'Proveedores conectados'],
  ['models', 'Modelos escaneados'],
  ['models_free', 'Modelos gratuitos'],
  ['keys', 'API Keys configuradas'],
  ['projects', 'Proyectos'],
  ['conversations', 'Conversaciones'],
]

export function HomeDashboard({ onNavigate }: { onNavigate: (id: string) => void }) {
  const { data, error } = useApi<Record<string, number>>('/stats')
  return (
    <div className="mx-auto max-w-4xl">
      <h2 className="text-balance text-2xl font-semibold">HIMIKO AI HUB</h2>
      <p className="mt-1 text-pretty text-muted-foreground">Empieza añadiendo una clave en API Manager, escanea sus modelos y abre AI Chat.</p>
      {error && <p role="alert" className="mt-4 rounded-md border border-destructive/60 px-3 py-2 text-sm text-destructive">No se pudo contactar con el núcleo Rust.</p>}
      <section aria-label="Estadísticas" className="mt-6 grid grid-cols-2 gap-3 md:grid-cols-3">
        {STATS.map(([k, label]) => (
          <div key={k} className="rounded-lg border border-border bg-card p-4">
            <p className="text-sm text-muted-foreground">{label}</p>
            <p className="mt-2 text-xl font-semibold">{data ? data[k] : '—'}</p>
          </div>
        ))}
      </section>
      <section aria-label="Módulos" className="mt-8">
        <ul className="grid gap-2 md:grid-cols-2">
          {SCREENS.filter((s) => s.id !== 'home').map((s) => (
            <li key={s.id}>
              <button onClick={() => onNavigate(s.id)} className="flex w-full items-center gap-3 rounded-lg border border-border bg-card px-4 py-3 text-left transition-colors hover:border-primary">
                <s.icon className="size-5 text-accent" aria-hidden />
                <span className="flex-1 text-sm">{s.label}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>
    </div>
  )
}
